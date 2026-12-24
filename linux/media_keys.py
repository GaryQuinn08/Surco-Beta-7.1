"""Local MPRIS bridge. No network, filesystem access or browser credentials."""
import dbus
import dbus.service
import json
import os
import sys
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

ROOT = "org.mpris.MediaPlayer2"
PLAYER = ROOT + ".Player"
PROPS = "org.freedesktop.DBus.Properties"
PATH = "/org/mpris/MediaPlayer2"
DBusGMainLoop(set_as_default=True)
loop = GLib.MainLoop()


def command(action, value=0):
    print(action, float(value), flush=True)


class Player(dbus.service.Object):
    def __init__(self, bus, initial):
        self.values = {
            ROOT: dict(Identity="Surco Beta", DesktopEntry="com.surco.Beta", CanQuit=False,
                       CanRaise=False, HasTrackList=False, SupportedUriSchemes=dbus.Array([],signature="s"),
                       SupportedMimeTypes=dbus.Array([],signature="s")),
            PLAYER: dict(CanControl=True, CanPause=True, CanPlay=True, CanGoPrevious=True,
                         Rate=1.0, MinimumRate=1.0, MaximumRate=1.0)}
        self.update(initial, False)
        super().__init__(bus, PATH)
        self.name = dbus.service.BusName(ROOT+".surco_beta.instance"+str(os.getpid()),bus=bus,do_not_queue=True)

    def update(self, state, emit=True):
        props = self.values[PLAYER]
        track = dbus.ObjectPath(PATH+"/track/"+str(state["track"]))
        meta = dbus.Dictionary({"mpris:trackid":track, "xesam:title":state["title"],
            "xesam:artist":dbus.Array([state["artist"]],signature="s"),
            "mpris:length":dbus.Int64(int(state["duration"]*1000000))},signature="sv")
        pos = dbus.Int64(int(state["position"]*1000000))
        changed = dict(PlaybackStatus=state["status"],Metadata=meta,Volume=dbus.Double(state["volume"]),
                       CanGoNext=state["next"],CanSeek=state["duration"]>0)
        changed = {k:v for k,v in changed.items() if props.get(k)!=v}
        old = props.get("Position",pos)
        props.update(changed)
        props["Position"]=pos
        if emit and changed:
            self.PropertiesChanged(PLAYER,changed,[])
        if emit and abs(int(pos)-int(old))>2500000:
            self.Seeked(pos)

    @dbus.service.method(PROPS,in_signature="ss",out_signature="v")
    def Get(self, interface, key):
        return self.values[interface][key]

    @dbus.service.method(PROPS,in_signature="s",out_signature="a{sv}")
    def GetAll(self, interface):
        return self.values[interface]

    @dbus.service.method(PROPS,in_signature="ssv",out_signature="")
    def Set(self, interface, key, value):
        if interface==PLAYER and key=="Volume":
            command("volume",min(1,max(0,float(value))))
        else:
            raise dbus.exceptions.DBusException("Read only", name="org.freedesktop.DBus.Error.PropertyReadOnly")

    @dbus.service.signal(PROPS,signature="sa{sv}as")
    def PropertiesChanged(self, interface, changed, invalidated):
        pass

    @dbus.service.signal(PLAYER,signature="x")
    def Seeked(self, position):
        pass

    @dbus.service.method(PLAYER)
    def PlayPause(self): command("toggle")
    @dbus.service.method(PLAYER)
    def Play(self): command("play")
    @dbus.service.method(PLAYER)
    def Pause(self): command("pause")
    @dbus.service.method(PLAYER)
    def Stop(self): command("stop")
    @dbus.service.method(PLAYER)
    def Next(self): command("next")
    @dbus.service.method(PLAYER)
    def Previous(self): command("previous")
    @dbus.service.method(PLAYER,in_signature="x")
    def Seek(self, offset): command("relative",offset/1000000)
    @dbus.service.method(PLAYER,in_signature="ox")
    def SetPosition(self, track, position):
        if track==self.values[PLAYER]["Metadata"]["mpris:trackid"]:
            command("seek",position/1000000)


buf = b""
player = None
def receive(fd, condition):
    global buf, player
    data = os.read(fd,65536)
    if not data:
        loop.quit()
        return False
    buf += data
    while b"\n" in buf:
        row, buf = buf.split(b"\n",1)
        state = json.loads(row)
        if player is None:
            player=Player(dbus.SessionBus(),state)
        else:
            player.update(state)
    return True

GLib.io_add_watch(0,GLib.IO_IN|GLib.IO_HUP,receive)
loop.run()
