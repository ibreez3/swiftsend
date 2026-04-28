import SwiftUI
import Combine

struct Peer: Identifiable, Hashable {
    let id = UUID()
    let userId: String
    let nickname: String
    let deviceName: String
    let online: Bool
    
    func hash(into hasher: inout Hasher) { hasher.combine(userId) }
    static func == (lhs: Peer, rhs: Peer) -> Bool { lhs.userId == rhs.userId }
}

struct TransferItem: Identifiable {
    let id = UUID()
    let fileName: String
    let transferId: String
    var progress: Double = 0
    var speedText: String = ""
    var statusText: String = "Waiting"
    var isTransferring: Bool { statusText == "Transferring" || statusText == "Waiting" }
}

class AppState: ObservableObject {
    @Published var isOnboarded = false
    @Published var nickname = ""
    @Published var userId = ""
    @Published var serverAddr = "https://localhost:4433"
    @Published var saveDir = "~/Downloads"
    @Published var peers: [Peer] = []
    @Published var selectedPeerId: String?
    @Published var transfers: [TransferItem] = []
    
    var selectedPeer: Peer? {
        guard let id = selectedPeerId else { return nil }
        return peers.first { $0.userId == id }
    }
    
    let bridge = SwiftSendBridge()
    private var refreshTimer: Timer?
    
    init() {
        checkOnboarding()
    }
    
    func checkOnboarding() {
        userId = bridge.getUserId()
        nickname = bridge.getNickname()
        isOnboarded = !userId.isEmpty && !nickname.isEmpty
    }
    
    func completeOnboarding(nickname: String) {
        self.nickname = nickname
        bridge.register(nickname: nickname)
        userId = bridge.getUserId()
        isOnboarded = true
        startHeartbeat()
    }
    
    func refreshPeers() {
        let peerJson = bridge.getOnlinePeers()
        if let data = peerJson.data(using: .utf8),
           let decoded = try? JSONDecoder().decode([PeerData].self, from: data) {
            peers = decoded.map { Peer(userId: $0.user_id, nickname: $0.nickname, deviceName: $0.device_name, online: $0.online) }
        }
    }
    
    func selectFiles() {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = true
        if panel.runModal() == .OK {
            for url in panel.urls {
                sendFile(url)
            }
        }
    }
    
    func handleDrop(_ providers: [NSItemProvider]) {
        for provider in providers {
            provider.loadItem(forTypeIdentifier: "public.file-url", options: nil) { data, _ in
                if let data = data as? Data, let url = URL(dataRepresentation: data, relativeTo: nil) {
                    DispatchQueue.main.async { self.sendFile(url) }
                }
            }
        }
    }
    
    func sendFile(_ url: URL) {
        guard let peer = selectedPeer else { return }
        let transferId = bridge.sendFile(toUserId: peer.userId, filePath: url.path)
        if !transferId.isEmpty {
            let item = TransferItem(fileName: url.lastPathComponent, transferId: transferId, statusText: "Transferring")
            transfers.append(item)
        }
    }
    
    func cancelTransfer(_ id: UUID) {
        if let idx = transfers.firstIndex(where: { $0.id == id }) {
            bridge.cancelTransfer(transfers[idx].transferId)
            transfers[idx].statusText = "Canceled"
        }
    }
    
    func startHeartbeat() {
        refreshTimer = Timer.scheduledTimer(withTimeInterval: 10, repeats: true) { _ in
            self.bridge.sendHeartbeat()
            self.refreshPeers()
        }
    }
}

struct PeerData: Codable {
    let user_id: String
    let nickname: String
    let device_name: String
    let online: Bool
}
