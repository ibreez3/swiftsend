import SwiftUI

struct ContentView: View {
    @EnvironmentObject var appState: AppState
    
    var body: some View {
        NavigationView {
            PeerListView()
            if appState.selectedPeer != nil {
                TransferView()
            } else {
                Text("Select a peer to send files")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .foregroundColor(.secondary)
            }
        }
    }
}
