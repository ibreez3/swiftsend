# SwiftSend 执行计划

版本：v0.1  
状态：已确认  

---

## Phase 0: 项目骨架搭建

| # | 任务 | 产出 |
|---|------|------|
| 0.1 | 初始化 Cargo workspace 结构 | `Cargo.toml` + 3 个 crate 目录 |
| 0.2 | 定义 protobuf（signaling.proto + transfer.proto） | `crates/proto/` |
| 0.3 | 配置 build.rs（prost/tonic 代码生成） | 可编译通过 |
| 0.4 | 初始化 macOS SwiftUI 项目 | `clients/macos/` |
| 0.5 | 初始化 Windows WinUI 3 项目 | `clients/windows/` |

**里程碑**: 所有项目骨架可编译/构建，workspace 依赖关系打通。

---

## Phase 1: Rust Core — identity 模块 `DONE`

| # | 任务 | 产出 |
|---|------|------|
| 1.1 | Ed25519 密钥对生成与序列化 | `identity::keypair` |
| 1.2 | MAC 地址读取（多网卡筛选策略：有线 > Wi-Fi > 排除虚拟） | `identity::device` |
| 1.3 | 密钥本地加密存储（macOS Keychain / Windows DPAPI） | `identity::keystore` |
| 1.4 | 注册请求构造 + userId 生成算法 | `identity::registration` |
| 1.5 | 单元测试 | 密钥生成/存储/读取、MAC 筛选 |

**里程碑**: 客户端可以生成身份、持久化密钥、构造注册请求。

---

## Phase 2: Rust Core — transport 模块 `DONE`

| # | 任务 | 产出 |
|---|------|------|
| 2.1 | quinn 客户端 Endpoint 配置（TLS、ALPN） | `transport::quic` |
| 2.2 | quinn 服务端 Endpoint 配置 | `transport::quic` |
| 2.3 | P2P 双向并发连接逻辑（candidates 并行尝试 + 竞速） | `transport::p2p` |
| 2.4 | P2P 超时降级触发器 | `transport::p2p` |
| 2.5 | Relay 连接建立 + authToken 提交 | `transport::relay` |
| 2.6 | 自签证书生成与 pin 逻辑 | `transport::cert` |
| 2.7 | 集成测试（两个本地 Endpoint 互相连接） | |

**里程碑**: 两个本地进程可通过 P2P QUIC 建立连接，超时自动降级逻辑可触发。

---

## Phase 3: Rust Core — protocol 模块 `DONE`

| # | 任务 | 产出 |
|---|------|------|
| 3.1 | HandshakeRequest/Response 序列化与交换 | `protocol::handshake` |
| 3.2 | 分片读写（ChunkHeader + ChunkData） | `protocol::chunk` |
| 3.3 | 接收端 BitVec 分片追踪 | `protocol::chunk` |
| 3.4 | SHA-256 文件级校验 | `protocol::checksum` |
| 3.5 | 断点续传状态序列化（持久化到临时文件） | `protocol::resume` |
| 3.6 | 目录打包/解包（zip） | `protocol::pack` |
| 3.7 | 单文件发送/接收完整流程 | `protocol::transfer` |
| 3.8 | 集成测试（发送端→接收端，本地 loopback） | |

**里程碑**: 两个本地进程可通过 QUIC stream 完成单文件传输 + 校验 + 断点续传。

---

## Phase 4: Rust Core — signaling 模块 `DONE`

| # | 任务 | 产出 |
|---|------|------|
| 4.1 | gRPC 客户端封装（Register/Heartbeat/ListPeers） | `signaling::client` |
| 4.2 | SubscribeEvents 流式订阅（来电/上下线通知） | `signaling::client` |
| 4.3 | RequestTransfer / AcceptTransfer / RejectTransfer | `signaling::client` |
| 4.4 | ReportTransferResult | `signaling::client` |
| 4.5 | FFI 接口层实现 | `ffi.rs` |
| 4.6 | 单元测试（mock gRPC server） | |

**里程碑**: Rust Core 具备完整的 FFI 接口，UI 层可调用所有功能。

---

## Phase 5: Server — Directory 服务 `DONE`

| # | 任务 | 产出 |
|---|------|------|
| 5.1 | SQLite 初始化 + schema 迁移 | `storage::sqlite` |
| 5.2 | 用户注册表 CRUD | `directory::registry` |
| 5.3 | authToken 生成与签名（Ed25519） | `directory::auth` |
| 5.4 | 在线状态管理（心跳 + 超时清理） | `directory::presence` |
| 5.5 | gRPC 服务实现（6 个 RPC） | `directory::service` |
| 5.6 | Trace Log 记录与查询 | `directory::trace` |
| 5.7 | 服务端配置（端口/证书/限参） | `config.rs` |
| 5.8 | 集成测试（客户端注册→发现→传输协调） | |

**里程碑**: 客户端可注册、发现在线用户、协调传输请求。

---

## Phase 6: Server — Relay 服务 `STUB`

| # | 任务 | 产出 |
|---|------|------|
| 6.1 | QUIC 监听 + 连接接受 | `relay::proxy` |
| 6.2 | authToken 校验（与 Directory 内部 gRPC 通信） | `relay::auth` |
| 6.3 | 双向 stream 管道转发 | `relay::proxy` |
| 6.4 | 并发连接数限制 + 令牌桶带宽限速 | `relay::limiter` |
| 6.5 | Trace 上报 | `relay::proxy` |
| 6.6 | 集成测试（A→Relay→B 完整传输） | |

**里程碑**: P2P 失败时自动降级到 Relay 仍可完成传输。

---

## Phase 7: macOS 客户端

| # | 任务 | 产出 |
|---|------|------|
| 7.1 | Rust dylib 编译脚本 + Xcode 集成 | `build_dylib.sh` |
| 7.2 | Swift FFI Bridge 层封装 | `Bridge/` |
| 7.3 | 首次启动引导界面（输入昵称→注册） | Views/Onboarding |
| 7.4 | 主界面：在线同事列表 | Views/PeerList |
| 7.5 | 发送文件：文件选择 / 拖拽 / 右键菜单 | Views/SendFile |
| 7.6 | 接收文件：来电通知弹窗（接受/拒绝） | Views/ReceiveAlert |
| 7.7 | 传输进度面板（速度/剩余时间/暂停/取消） | Views/TransferProgress |
| 7.8 | 传输队列管理 | Views/TransferQueue |
| 7.9 | 系统托盘 + 通知 | Views/Tray |
| 7.10 | 设置页（保存路径/证书管理） | Views/Settings |
| 7.11 | 端到端测试（两台 macOS 互传） | |

**里程碑**: macOS 客户端完整可用，满足 PRD 验收标准。

---

## Phase 8: Windows 客户端

| # | 任务 | 产出 |
|---|------|------|
| 8.1 | Rust dll 编译脚本 + VS 集成 | `build_dll.ps1` |
| 8.2 | C# P/Invoke Bridge 层封装 | `Bridge/` |
| 8.3 | 首次启动引导界面 | 同 macOS 功能 |
| 8.4 | 主界面：在线同事列表 | |
| 8.5 | 发送/接收文件 UI | |
| 8.6 | 传输进度/队列 | |
| 8.7 | 系统托盘 + 通知 | |
| 8.8 | 设置页 | |
| 8.9 | 端到端测试 | |

**里程碑**: Windows 客户端功能与 macOS 对齐。

---

## Phase 9: 联调与验收

| # | 任务 | 产出 |
|---|------|------|
| 9.1 | macOS ↔ macOS 直连传 2GB 文件 | 验收通过 |
| 9.2 | Windows ↔ Windows 直连传 2GB 文件 | 验收通过 |
| 9.3 | macOS ↔ Windows 跨平台传输 | 验收通过 |
| 9.4 | 防火墙阻断 UDP → 自动降级 Relay | 验收通过 |
| 9.5 | 传输中断 10 秒恢复 → 断点续传 | 验收通过 |
| 9.6 | 500 个小文件目录打包传输 | 验收通过 |
| 9.7 | 服务端 Trace 查询验证 | 验收通过 |
| 9.8 | 性能基线测试（吞吐/延迟/握手耗时） | 测试报告 |

---

## 依赖关系

```mermaid
graph LR
    P0[Phase 0 骨架] --> P1[Phase 1 identity]
    P0 --> P2[Phase 2 transport]
    P1 --> P3[Phase 3 protocol]
    P2 --> P3
    P3 --> P4[Phase 4 signaling]
    P0 --> P5[Phase 5 Directory]
    P1 --> P5
    P4 --> P5
    P2 --> P6[Phase 6 Relay]
    P5 --> P6
    P4 --> P7[Phase 7 macOS UI]
    P4 --> P8[Phase 8 Windows UI]
    P6 --> P9[Phase 9 联调验收]
    P7 --> P9
    P8 --> P9
```

**可并行的路径**: Phase 5 + Phase 6（服务端）可以与 Phase 3 + Phase 4（客户端核心）并行推进。Phase 7 和 Phase 8 也可并行。
