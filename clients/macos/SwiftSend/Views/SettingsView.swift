import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var appState: AppState
    
    var body: some View {
        Form {
            TextField("Nickname", text: $appState.nickname)
            TextField("Server Address", text: $appState.serverAddr)
            TextField("Save Directory", text: $appState.saveDir)
            TextField("User ID", text: .constant(appState.userId))
                .disabled(true)
        }
        .padding()
        .frame(width: 400, height: 250)
    }
}
