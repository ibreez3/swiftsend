# SwiftSend 技术架构设计

版本：v0.1  
状态：草案  

---

## 1. 架构总览

```mermaid
graph TB
    subgraph macOS["macOS Client"]
        SwiftUI["SwiftUI UI"]
        CoreA["Rust Core (shared lib)"]
        SwiftUI -- FFI --> CoreA
    end

    subgraph Windows["Windows Client"]
        WinUI["WinUI 3 / C#"]
        CoreW["Rust Core (shared lib)"]
        WinUI -- FFI --> CoreW
    end

    subgraph Server["Server (Rust)"]
        Directory["Directory (Signaling / gRPC)"]
        Relay["Relay (QUIC Proxy)"]
    end

    CoreA -- "QUIC / gRPC" --> Directory
    CoreW -- "QUIC / gRPC" --> Directory
    CoreA -- "QUIC" --> Relay
    CoreW -- "QUIC" --> Relay
    CoreA -. "P2P QUIC" .-> CoreW
    Relay -. "internal gRPC" .-> Directory
```

---

## 2. 技术选型

### 2.1 总表

| 组件 | 技术选型 | 说明 |
|------|---------|------|
| macOS UI | SwiftUI | 原生体验，最低 macOS 12+ |
| Windows UI | WinUI 3 + C# | 原生体验，Windows 10 1809+ |
| 客户端核心 | Rust (dylib/cdylib) | 通过 FFI 供 UI 层调用，两平台共用 |
| QUIC 库 | quinn (Rust) | 成熟的纯 Rust QUIC 库，基于 rustls |
| TLS | rustls | 无 OpenSSL 依赖，易于交叉编译 |
| 序列化 | protobuf (prost) | 客户端与服务端共用 .proto 定义 |
| 服务端 | Rust (tokio) | 与客户端共用核心模块，异步运行时 |
| 信令协议 | gRPC (HTTP/2) | 客户端 ↔ Directory 的注册、发现、通知 |
| 数据传输 | QUIC stream | P2P 直连 & Relay 中继共用 |
| 存储 | SQLite (rusqlite) | Directory 用户注册表 + Trace 日志 |
| 日志 | tracing (Rust) | 结构化日志，统一客户端和服务端 |
| 构建 | Cargo workspace | 单 workspace 管理 core / server / proto |

### 2.2 为什么选 Rust 服务端

1. **与客户端共享核心代码** — 传输协议、序列化、身份认证模块完全复用
2. **quinn 是 Rust 生态最成熟的 QUIC 库** — 客户端和服务端用同一个库，行为一致
3. **零成本抽象** — Relay 转发对性能敏感，Rust 无 GC 暂停
4. **单语言降低维护成本** — 不需要在 Go ↔ Rust 之间同步协议变更

---

## 3. Rust Core 模块设计（客户端 & 服务端共用）

```
swiftsend-core/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── identity/          # 身份与密钥管理
│   │   ├── mod.rs
│   │   ├── keypair.rs     # Ed25519 密钥对生成、存储、签名
│   │   ├── device.rs      # MAC 地址读取、设备指纹
│   │   └── registration.rs # 注册请求构造
│   ├── transport/         # QUIC 传输层
│   │   ├── mod.rs
│   │   ├── quic.rs        # quinn 连接管理、配置
│   │   ├── p2p.rs         # P2P 直连逻辑（双向并发尝试）
│   │   └── relay.rs       # Relay 连接逻辑
│   ├── protocol/          # 应用层传输协议
│   │   ├── mod.rs
│   │   ├── handshake.rs   # 传输会话握手（元信息交换、authToken）
│   │   ├── chunk.rs       # 分片定义、分片范围追踪
│   │   ├── checksum.rs    # SHA-256 校验
│   │   └── pack.rs        # 目录打包/解包（zip）
│   ├── signaling/         # 与 Directory 通信
│   │   ├── mod.rs
│   │   ├── client.rs      # gRPC 客户端封装
│   │   └── types.rs       # 注册、发现、通知等消息类型
│   ├── error.rs           # 统一错误类型
│   └── config.rs          # 配置管理（分片大小、超时、端口等）
├── proto/                 # protobuf 定义
│   ├── signaling.proto    # 信令协议
│   └── transfer.proto     # 传输协议（握手元信息）
└── tests/
```

### 3.1 模块职责

| 模块 | 职责 | 关键接口 |
|------|------|---------|
| `identity` | 密钥生成存储、MAC 读取、身份注册请求构造 | `generate_keypair()`, `get_mac_addresses()`, `build_registration()` |
| `transport::quic` | quinn 客户端/服务端配置、连接管理 | `create_client_endpoint()`, `create_server_endpoint()` |
| `transport::p2p` | P2P 双向并发连接、超时降级 | `try_p2p_connect(candidates, timeout)` → `Connection` |
| `transport::relay` | Relay 连接建立、authToken 提交 | `connect_relay(relay_addr, token)` |
| `protocol` | 分片读写、校验、断点续传状态管理 | `send_file()`, `recv_file()`, `resume_transfer()` |
| `signaling` | gRPC 客户端：注册、发现、传输请求 | `register()`, `discover_peers()`, `request_transfer()` |

### 3.2 FFI 接口（供 UI 层调用）

Rust Core 编译为动态库（macOS: `.dylib`, Windows: `.dll`），通过 C FFI 暴露接口：

```rust
// swiftsend-core/src/ffi.rs

#[no_mangle]
pub extern "C" fn swiftsend_init(config_path: *const c_char) -> i32;

#[no_mangle]
pub extern "C" fn swiftsend_register(nickname: *const c_char) -> *mut c_char; // → userId JSON

#[no_mangle]
pub extern "C" fn swiftsend_get_online_peers() -> *mut c_char; // → JSON array

#[no_mangle]
pub extern "C" fn swiftsend_send_file(peer_id: *const c_char, file_path: *const c_char) -> *mut c_char; // → transferId

#[no_mangle]
pub extern "C" fn swiftsend_cancel_transfer(transfer_id: *const c_char) -> i32;

#[no_mangle]
pub extern "C" fn swiftsend_accept_transfer(transfer_id: *const c_char, save_dir: *const c_char) -> i32;

#[no_mangle]
pub extern "C" fn swiftsend_reject_transfer(transfer_id: *const c_char, reason: *const c_char) -> i32;

// 回调：UI 层注册回调接收异步事件（进度、通知、状态变更）
type EventCallback = extern "C" fn(event_type: i32, payload: *const c_char);
#[no_mangle]
pub extern "C" fn swiftsend_set_event_callback(cb: EventCallback);
```

UI 层通过 `swiftsend_set_event_callback` 接收所有异步事件（传输进度、来电通知、对端上下线等），避免轮询。

---

## 4. 服务端架构

### 4.1 整体结构

```
swiftsend-server/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── directory/           # Directory / Signaling 服务
│   │   ├── mod.rs
│   │   ├── service.rs       # gRPC 服务实现
│   │   ├── registry.rs      # 用户注册表（内存 + SQLite 持久化）
│   │   ├── auth.rs          # authToken 生成与校验
│   │   ├── presence.rs      # 在线状态管理、通知推送
│   │   └── trace.rs         # Trace Log 记录与查询
│   ├── relay/               # Relay 中继服务
│   │   ├── mod.rs
│   │   ├── proxy.rs         # QUIC stream 双向管道转发
│   │   ├── auth.rs          # Relay 鉴权（校验 token、transferId）
│   │   └── limiter.rs       # 并发连接数、带宽限速
│   ├── config.rs            # 服务端配置
│   ├── storage/
│   │   ├── mod.rs
│   │   └── sqlite.rs        # SQLite 封装
│   └── cert.rs              # TLS 证书加载/生成
├── proto/                   # 与 core 共用 .proto
└── migrations/              # SQLite schema 迁移
```

### 4.2 Directory 服务（gRPC）

Directory 负责：
1. **用户注册** — 接收 `{publicKey, MAC, nickname}`，生成并返回 `userId`
2. **在线管理** — 客户端定期心跳，维护在线列表与候选地址
3. **传输协调** — 发送方发起请求 → Directory 生成 `transferId` + `authToken` → 通知接收方
4. **Trace 记录** — 记录传输全生命周期事件

```protobuf
// proto/signaling.proto (核心接口)

service Directory {
  // 注册/更新身份
  rpc Register(RegisterRequest) returns (RegisterResponse);
  // 心跳（保持在线、更新候选地址）
  rpc Heartbeat(HeartbeatRequest) returns (HeartbeatResponse);
  // 获取在线用户列表
  rpc ListOnlinePeers(ListPeersRequest) returns (ListPeersResponse);
  // 发起传输请求（Directory 生成 transferId + token，通知接收方）
  rpc RequestTransfer(TransferRequest) returns (TransferResponse);
  // 传输结果上报
  rpc ReportTransferResult(TransferResultRequest) returns (TransferResultResponse);
  // 流式事件订阅（来电通知、对端上下线等）
  rpc SubscribeEvents(SubscribeRequest) returns (stream PeerEvent);
}
```

### 4.3 Relay 服务（QUIC Proxy）

Relay 工作流程：

```mermaid
sequenceDiagram
    participant A as Client A
    participant R as Relay
    participant B as Client B

    A->>R: QUIC connect + authToken + transferId
    B->>R: QUIC connect + authToken + transferId
    R->>R: 校验双方 token 匹配同一 transferId
    R-->>A: 连接确认
    R-->>B: 连接确认
    A->>R: QUIC stream (file data)
    R->>B: QUIC stream (file data, 转发)
    Note over R: 无状态 bytes 管道，不解析内容
```

关键设计：
- **无状态转发** — Relay 不解析文件内容，只做 bytes 管道
- **per-stream 鉴权** — 每个 QUIC stream 绑定一个 transferId
- **背压控制** — 利用 QUIC stream 自带的 flow control，防止一端过快导致 Relay 内存膨胀
- **限速** — 令牌桶算法，可配置 per-transfer 带宽上限

### 4.4 数据存储（SQLite）

**MVP 表结构：**

```sql
-- 用户注册表
CREATE TABLE users (
    user_id     TEXT PRIMARY KEY,     -- 由 publicKey hash 生成
    public_key  BLOB NOT NULL,        -- Ed25519 公钥
    mac_address TEXT NOT NULL,         -- 绑定的 MAC 地址
    nickname    TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    UNIQUE(public_key, mac_address)
);

-- 在线状态（内存缓存，SQLite 做持久化备份）
CREATE TABLE presence (
    user_id       TEXT PRIMARY KEY REFERENCES users(user_id),
    device_name   TEXT,
    candidates    TEXT,               -- JSON: [{ip, port, type, priority}]
    last_heartbeat INTEGER NOT NULL,
    status        TEXT DEFAULT 'online'
);

-- Trace 日志
CREATE TABLE transfer_trace (
    transfer_id   TEXT PRIMARY KEY,
    from_user_id  TEXT NOT NULL,
    to_user_id    TEXT NOT NULL,
    file_count    INTEGER,
    total_bytes   INTEGER,
    mode          TEXT,               -- 'p2p' / 'relay'
    status        TEXT DEFAULT 'pending',  -- pending/accepted/running/success/failed/canceled/rejected
    fail_reason   TEXT,
    created_at    INTEGER NOT NULL,
    accepted_at   INTEGER,
    started_at    INTEGER,
    completed_at  INTEGER
);
CREATE INDEX idx_trace_time ON transfer_trace(created_at);
CREATE INDEX idx_trace_users ON transfer_trace(from_user_id, to_user_id);
```

---

## 5. 通信协议设计

### 5.1 通道总览

| 通道 | 协议 | 用途 |
|------|------|------|
| Client ↔ Directory | gRPC (HTTP/2 + TLS) | 注册、心跳、发现、传输协调、事件通知 |
| Client ↔ Client (P2P) | QUIC (UDP + TLS 1.3) | 直连文件传输 |
| Client ↔ Relay | QUIC (UDP + TLS 1.3) | 中继文件传输 |
| Relay ↔ Directory | 内部 gRPC | Token 校验、Trace 上报 |

### 5.2 P2P/Relay 传输协议（QUIC stream 上层）

客户端之间（无论直连还是经 Relay）使用统一的应用层协议：

```mermaid
graph TB
    subgraph QUIC["QUIC Connection"]
        Control["Stream 0: Control (双向)<br/>HandshakeRequest/Response<br/>Pause/Resume/Cancel<br/>ChunkAck / ChunkNack"]
        Data["Stream 1..N: Data (单向, 发送→接收)<br/>FileHeader (name, size, hash)<br/>ChunkHeader (index, offset)<br/>ChunkData (bytes)<br/>FileFooter (hash verification)"]
    end
```

**protobuf 定义（传输握手与分片）：**

```protobuf
// proto/transfer.proto

message HandshakeRequest {
    string transfer_id = 1;
    string auth_token = 2;
    string from_user_id = 3;
    FileInfo file_info = 4;         // 文件元信息
    TransferConfig config = 5;      // chunk_size 等
}

message HandshakeResponse {
    bool accept = 1;
    string reject_reason = 2;       // 仅 reject 时
    TransferConfig config = 3;      // 协商后的配置
}

message FileInfo {
    string name = 1;
    uint64 size = 2;
    int64  mtime = 3;               // optional
    string sha256 = 4;
    bool   is_archive = 5;          // 是否为打包文件
}

message ChunkHeader {
    uint32 chunk_index = 1;
    uint64 offset = 2;
    uint32 length = 3;
}

message FileFooter {
    string sha256 = 1;
    uint64 total_size = 2;
}

message ControlMessage {
    oneof msg {
        PauseRequest pause = 1;
        ResumeRequest resume = 2;
        CancelRequest cancel = 3;
        ChunkAck chunk_ack = 4;
        ChunkNack chunk_nack = 5;
        ProgressUpdate progress = 6;
    }
}

message ChunkAck {
    uint32 chunk_index = 1;
}

message ChunkNack {
    uint32 chunk_index = 1;
    string reason = 2;
}
```

### 5.3 断点续传机制

```mermaid
sequenceDiagram
    participant S as 发送端
    participant R as 接收端

    Note over R: 维护 received_chunks: BitVec<br/>(每个 bit 表示一个 chunk 是否已收)

    Note over S,R: 连接中断...
    Note over S,R: 连接重建

    R->>S: 发送 received_chunks bitmap
    S->>S: 计算缺失 chunks
    S->>R: 发送缺失的 chunk data
    R->>R: 更新 received_chunks
    S->>R: FileFooter (完成)
    R->>R: 校验整文件 SHA-256
    alt 校验成功
        R-->>S: 传输完成
    else 校验失败
        R->>S: ChunkNack (请求重传缺失部分)
    end
```

---

## 6. P2P 连接与降级流程

```mermaid
sequenceDiagram
    participant A as Client A 发送方
    participant D as Directory
    participant B as Client B 接收方
    participant R as Relay

    A->>D: RequestTransfer(B, fileInfo)
    D->>D: 生成 transferId + authToken
    D->>B: PeerEvent.TransferIncoming
    B->>D: AcceptTransfer(transferId)
    D-->>A: 下发 B 的候选地址 + authToken
    D-->>B: 下发 A 的候选地址 + authToken

    par 双向并发 P2P 尝试
        A->>B: QUIC connect A to B
    and
        B->>A: QUIC connect B to A
    end

    alt P2P 成功 T < 1.5s
        A->>B: 使用先成功的连接, 开始传输
    else P2P 超时或失败, 降级 Relay
        A->>R: QUIC connect + authToken
        B->>R: QUIC connect + authToken
        R->>R: 校验双方 token 匹配
        A->>R: file data stream
        R->>B: file data stream 转发
    end

    B->>B: 校验 SHA-256
    B->>D: ReportTransferResult(success)
    A->>D: ReportTransferResult(success)
```

---

## 7. 安全设计

### 7.1 身份与密钥

```mermaid
flowchart TD
    Start["首次启动"] --> GenKey["生成 Ed25519 密钥对"]
    GenKey --> StoreKey["本地加密存储<br/>macOS: Keychain Services<br/>Windows: DPAPI"]
    StoreKey --> ReadMAC["读取主 MAC 地址<br/>优先有线网卡, 排除虚拟网卡"]
    ReadMAC --> InputName["用户输入昵称/姓名"]
    InputName --> Register["构造注册请求<br/>{publicKey, macAddress, nickname}"]
    Register --> GenUID["Directory 生成 userId<br/>SHA-256(publicKey || mac)[0..16]"]
    GenUID --> Done["注册完成"]
```

### 7.2 多 MAC 地址处理

- 注册时只绑定 **一个主 MAC**（按优先级：有线 > Wi-Fi，排除虚拟网卡、loopback）
- 客户端存储绑定记录，后续启动校验 MAC 是否变化
- MAC 变化 = 设备变更 → 需重新注册（生成新 userId）或提示用户确认

### 7.3 authToken

```mermaid
classDiagram
    class AuthToken {
        +string transfer_id
        +string from_user_id
        +string to_user_id
        +timestamp expires_at
        +string mode "p2p | relay"
        +sign() Ed25519签名 (Directory 内部密钥)
        +verify() bool (客户端/Relay 用 Directory 公钥)
        Note: 有效期 5 分钟 (可配置)
    }
```

---

## 8. 项目结构（Cargo Workspace）

```
SwiftSend/
├── Cargo.toml                  # workspace root
├── crates/
│   ├── core/                   # swiftsend-core (dylib)
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   └── proto/
│   ├── server/                 # swiftsend-server (bin)
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   ├── migrations/
│   │   └── proto/              # symlink 或 build.rs 共享
│   └── proto/                  # 共享 protobuf 定义
│       ├── Cargo.toml          # 包含 prost 构建脚本
│       └── proto/
│           ├── signaling.proto
│           └── transfer.proto
├── clients/
│   ├── macos/                  # SwiftUI 项目
│   │   ├── SwiftSend.xcodeproj
│   │   ├── SwiftSend/
│   │   │   ├── Views/
│   │   │   ├── ViewModels/
│   │   │   └── Bridge/         # Rust FFI 封装
│   │   └── build_dylib.sh      # 编译 Rust 并拷贝 dylib
│   └── windows/                # WinUI 3 + C# 项目
│       ├── SwiftSend.sln
│       ├── SwiftSend/
│       │   ├── Views/
│       │   ├── ViewModels/
│       │   └── Bridge/         # Rust FFI P/Invoke 封装
│       └── build_dll.ps1
├── docs/
│   ├── swift-send-prd.md
│   └── architecture.md         # 本文件
└── scripts/
    └── build_all.sh
```

---

## 9. 关键依赖（Rust）

```toml
[workspace.dependencies]
quinn = "0.11"              # QUIC
rustls = "0.23"             # TLS
tokio = { version = "1", features = ["full"] }
prost = "0.13"              # protobuf
prost-types = "0.13"
tonic = "0.12"              # gRPC
tonic-build = "0.12"
rusqlite = { version = "0.31", features = ["bundled"] }
sha2 = "0.10"               # SHA-256
ed25519-dalek = "2"         # 签名
rand = "0.8"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tracing = "0.1"
tracing-subscriber = "0.3"
zip = "2"                   # 打包/解包
uuid = { version = "1", features = ["v4"] }
```

---

## 10. 开放技术决策（待确认）

| # | 问题 | 建议方案 | 备注 |
|---|------|---------|------|
| 1 | macOS 密钥存储 | Keychain Services (security-framework crate) | 加密存储私钥 |
| 2 | Windows 密钥存储 | DPAPI (windows crate) | 同上 |
| 3 | TLS 证书策略 | 服务端启动时自签生成，客户端首次连接时 pin | 局域网场景足够 |
| 4 | 心跳间隔 | 10 秒，30 秒无心跳判定离线 | 可配置 |
| 5 | gRPC 端口 | 4433 (Directory) | 可配置 |
| 6 | QUIC 端口 | 4433 (Relay), 客户端随机端口 | 可配置 |
| 7 | Trace 数据保留 | 30 天，SQLite 自动清理 | 可配置 |
| 8 | 最大并发传输 | 客户端 4，Relay 1000 连接 | 可配置 |
