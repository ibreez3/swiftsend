# SwiftSend

局域网 QUIC 点对点文件传输工具。P2P 直连优先，Relay 中继兜底，服务端轻量留痕。

## 架构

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

## 项目结构

```
SwiftSend/
├── crates/
│   ├── proto/          # 共享 protobuf 定义 (signaling + transfer)
│   ├── core/           # Rust 核心库 (cdylib + rlib)
│   └── server/         # 服务端 (Directory + Relay)
├── clients/
│   ├── macos/          # SwiftUI 客户端
│   └── windows/        # WinUI 3 + C# 客户端
├── docs/
│   └── architecture.md # 技术架构文档
├── swift-send-prd.md   # 产品需求文档
├── PLAN.md             # 执行计划
└── Cargo.toml          # workspace root
```

## 构建

```bash
# 构建 Rust workspace (proto + core + server)
cargo build

# 构建 release
cargo build --release
```

## 技术栈

| 组件 | 技术 |
|------|------|
| 客户端核心 | Rust (quinn + rustls) |
| macOS UI | SwiftUI |
| Windows UI | WinUI 3 + C# |
| 服务端 | Rust (tokio + tonic) |
| 信令协议 | gRPC (protobuf) |
| 数据传输 | QUIC (UDP + TLS 1.3) |
| 存储 | SQLite |

## 文档

- [产品需求文档 (PRD)](swift-send-prd.md)
- [技术架构](docs/architecture.md)
- [执行计划](PLAN.md)

## License

Private
