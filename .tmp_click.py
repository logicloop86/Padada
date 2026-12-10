import ctypes, time
u = ctypes.WinDLL('user32')
u.SetCursorPos(1400, 800); time.sleep(0.4)
u.SetCursorPos(1401, 801); time.sleep(0.2)
u.SetCursorPos(1400, 800); time.sleep(0.3)
u.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.1)
u.mouse_event(0x0004, 0, 0, 0, 0)
print('clicked')
