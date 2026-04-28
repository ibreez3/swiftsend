import SwiftUI

struct TransferListView: View {
    @EnvironmentObject var appState: AppState
    
    var body: some View {
        List(appState.transfers) { transfer in
            HStack {
                VStack(alignment: .leading) {
                    Text(transfer.fileName)
                        .font(.headline)
                    Text(transfer.statusText)
                        .font(.caption)
                        .foregroundColor(.secondary)
                }
                Spacer()
                if transfer.isTransferring {
                    ProgressView(value: transfer.progress)
                        .frame(width: 100)
                    Text(transfer.speedText)
                        .font(.caption)
                        .monospacedDigit()
                }
                if transfer.isTransferring {
                    Button("Cancel") {
                        appState.cancelTransfer(transfer.id)
                    }
                    .buttonStyle(.borderless)
                }
            }
        }
    }
}
