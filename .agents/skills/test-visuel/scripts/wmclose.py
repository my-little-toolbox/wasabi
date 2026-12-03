#!/usr/bin/env python3
"""Envoie WM_DELETE_WINDOW à une fenêtre X11 (clic sur la croix). Usage : wmclose.py <id>"""
import ctypes as c, sys
x = c.CDLL("libX11.so.6")
x.XOpenDisplay.restype = c.c_void_p
x.XInternAtom.argtypes = [c.c_void_p, c.c_char_p, c.c_int]; x.XInternAtom.restype = c.c_ulong
x.XSendEvent.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.c_long, c.c_void_p]
x.XFlush.argtypes = [c.c_void_p]
class Msg(c.Structure):
    _fields_ = [("type", c.c_int), ("serial", c.c_ulong), ("send_event", c.c_int), ("display", c.c_void_p),
                ("window", c.c_ulong), ("message_type", c.c_ulong), ("format", c.c_int), ("data", c.c_long * 5)]
class Event(c.Union):
    _fields_ = [("msg", Msg), ("pad", c.c_long * 24)]
d = x.XOpenDisplay(None); w = int(sys.argv[1])
e = Event(); e.msg.type = 33; e.msg.window = w; e.msg.format = 32
e.msg.message_type = x.XInternAtom(d, b"WM_PROTOCOLS", 0)
e.msg.data[0] = x.XInternAtom(d, b"WM_DELETE_WINDOW", 0)
x.XSendEvent(d, w, 0, 0, c.byref(e)); x.XFlush(d)
