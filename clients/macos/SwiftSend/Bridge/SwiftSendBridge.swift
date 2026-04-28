import Foundation

class SwiftSendBridge {
    private func callFFI(_ function: () -> UnsafeMutablePointer<CChar>?) -> String {
        guard let ptr = function() else { return "" }
        defer { swiftsend_free_string(ptr) }
        return String(cString: ptr)
    }
    
    func getVersion() -> String {
        callFFI { swiftsend_get_version() }
    }
    
    func register(nickname: String) {
        nickname.withCString { nick in
            _ = swiftsend_register(nick)
        }
    }
    
    func getUserId() -> String {
        callFFI { swiftsend_get_user_id() }
    }
    
    func getNickname() -> String {
        callFFI { swiftsend_get_nickname() }
    }
    
    func getOnlinePeers() -> String {
        callFFI { swiftsend_get_online_peers() }
    }
    
    func sendFile(toUserId: String, filePath: String) -> String {
        callFFI { toUserId.withCString { userId in
            filePath.withCString { path in
                swiftsend_send_file(userId, path)
            }
        }}
    }
    
    func cancelTransfer(_ transferId: String) {
        transferId.withCString { id in
            _ = swiftsend_cancel_transfer(id)
        }
    }
    
    func sendHeartbeat() {
        _ = swiftsend_heartbeat()
    }
}
