import SwiftUI

struct PeerListView: View {
    @EnvironmentObject var appState: AppState
    
    var body: some View {
        List(appState.peers, selection: $appState.selectedPeerId) { peer in
            HStack {
                Circle()
                    .fill(peer.online ? Color.green : Color.gray)
                    .frame(width: 10, height: 10)
                VStack(alignment: .leading) {
                    Text(peer.nickname)
                        .font(.headline)
                    Text(peer.deviceName)
                        .font(.caption)
                        .foregroundColor(.secondary)
                }
            }
            .tag(peer.userId)
        }
        .listStyle(.sidebar)
        .overlay(Group {
            if appState.peers.isEmpty {
                Text("No peers online")
                    .foregroundColor(.secondary)
            }
        })
        .onAppear {
            appState.refreshPeers()
        }
    }
}
