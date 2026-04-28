import SwiftUI

struct OnboardingView: View {
    @EnvironmentObject var appState: AppState
    @State private var nickname = ""
    
    var body: some View {
        VStack(spacing: 24) {
            Image(systemName: "paperplane.fill")
                .font(.system(size: 60))
                .foregroundColor(.blue)
            Text("Welcome to SwiftSend")
                .font(.largeTitle)
            Text("Enter your name to get started")
                .foregroundColor(.secondary)
            TextField("Your name", text: $nickname)
                .textFieldStyle(.roundedBorder)
                .frame(width: 250)
            Button("Get Started") {
                if !nickname.isEmpty {
                    appState.completeOnboarding(nickname: nickname)
                }
            }
            .buttonStyle(.borderedProminent)
            .disabled(nickname.isEmpty)
        }
        .padding(40)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
