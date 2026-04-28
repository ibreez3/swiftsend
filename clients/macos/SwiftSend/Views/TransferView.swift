import SwiftUI

struct TransferView: View {
    @EnvironmentObject var appState: AppState
    @State private var isDropTargeted = false
    
    var body: some View {
        VStack(spacing: 20) {
            if let peer = appState.selectedPeer {
                Text("Send to \(peer.nickname)")
                    .font(.title2)
                
                ZStack {
                    RoundedRectangle(cornerRadius: 12)
                        .strokeBorder(style: StrokeStyle(lineWidth: 2, dash: [8]))
                        .foregroundColor(isDropTargeted ? .blue : .gray.opacity(0.5))
                        .frame(height: 200)
                    
                    VStack(spacing: 8) {
                        Image(systemName: "arrow.up.doc")
                            .font(.system(size: 40))
                            .foregroundColor(.secondary)
                        Text("Drop files here")
                            .foregroundColor(.secondary)
                        Button("Browse Files") {
                            appState.selectFiles()
                        }
                        .buttonStyle(.borderedProminent)
                    }
                }
                .onDrop(of: [.fileURL], isTargeted: $isDropTargeted) { providers in
                    appState.handleDrop(providers)
                    return true
                }
            }
            
            Divider()
            
            TransferListView()
        }
        .padding()
    }
}
