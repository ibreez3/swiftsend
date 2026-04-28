#ifndef SwiftSendFFI_h
#define SwiftSendFFI_h

#include <stdint.h>

extern char* swiftsend_get_version(void);
extern int32_t swiftsend_init(const char* config_path);
extern char* swiftsend_register(const char* nickname);
extern char* swiftsend_get_user_id(void);
extern char* swiftsend_get_nickname(void);
extern char* swiftsend_get_online_peers(void);
extern char* swiftsend_send_file(const char* peer_id, const char* file_path);
extern int32_t swiftsend_cancel_transfer(const char* transfer_id);
extern int32_t swiftsend_heartbeat(void);
extern void swiftsend_free_string(char* s);
extern void swiftsend_set_event_callback(void (*cb)(int32_t event_type, const char* payload));

#endif
