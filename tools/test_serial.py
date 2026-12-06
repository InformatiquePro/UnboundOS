import usb.core
import usb.util

VID = 0x0483
PID = 0xA291

dev = usb.core.find(idVendor=VID, idProduct=PID)
if dev is None:
    raise RuntimeError("UnboundOS non détecté")

dev.set_configuration()

GET_VER = 0x01
GET_OS = 0x02
GET_ABI = 0x03
GET_HARDWARE = 0x04

def get(request):
    data = dev.ctrl_transfer(
        0xC0,  # vendor + device-to-host
        request,
        0,
        0,
        64,
    )
    return bytes(data).rstrip(b"\0").decode(errors="replace")

print("Version :", get(GET_VER))
print("OS      :", get(GET_OS))
print("ABI     :", get(GET_ABI))
print("Hardware:", get(GET_HARDWARE))
