"""Short-lived public catalog and audio lookups. No browser credentials."""
import json
import re
import sys

sys.path.insert(0, sys.argv[1])
mode, key = sys.argv[2:4]
valid = re.compile(r"[A-Za-z0-9_-]{11}$").fullmatch


def songs(items):
    output = []
    for item in items:
        vid = item.get("videoId") or ""
        if not valid(vid) or not item.get("title") or item.get("isAvailable") is False:
            continue
        if not clean_title(item["title"]):
            continue
        kind=item.get("videoType") or item.get("musicVideoType")
        if kind not in ("MUSIC_VIDEO_TYPE_ATV","MUSIC_VIDEO_TYPE_OMV") and not (
                not kind and item.get("album") and item.get("artists") and mode=="search"):
            continue
        artists = ", ".join(a.get("name") or "" for a in item.get("artists") or [])
        album = (item.get("album") or {}).get("name")
        thumbs = item.get("thumbnails") or []
        art = min(thumbs, key=lambda t: abs((t.get("width") or 0)-132), default={})
        output.append(dict(music=True, id=vid, title=item["title"][:200], artist=artists[:180],
                           album=(album or "YouTube Music")[:180], image=art.get("url") or "",
                           seconds=int(item.get("duration_seconds") or 0)))
        if len(output) == 50:
            break
    return output


def lookup():
    if mode == "audio":
        from yt_dlp import YoutubeDL
        if not valid(key):
            raise ValueError()
        with YoutubeDL(dict(quiet=True, no_warnings=True, cachedir=False, noplaylist=True,
                            socket_timeout=9, retries=1, extractor_retries=1,
                            format="bestaudio[ext=m4a][protocol=https]/bestaudio[ext=webm][protocol=https]")) as ydl:
            track = ydl.extract_info("https://www.youtube.com/watch?v="+key, download=False)
            return dict(url=track["url"], ext=track["ext"])
    from ytmusicapi import YTMusic
    catalog = YTMusic(language="en")
    if mode == "playlist":
        items = catalog.get_playlist(key, limit=None)["tracks"]
        for i in range(0,len(items),50):
            print(json.dumps(dict(batch=songs(items[i:i+50])),ensure_ascii=False),flush=True)
        return dict(mode="playlist",key=key)
    elif mode == "radio":
        items = catalog.get_watch_playlist(videoId=key, radio=True, limit=25)["tracks"]
    elif mode == "track":
        items = catalog.get_watch_playlist(videoId=key, limit=2)["tracks"]
        items = [t for t in items if t.get("videoId") == key]
    else:
        items = catalog.search(key, filter="songs", limit=20)

    return songs(items)


try:
    print(json.dumps(lookup(), ensure_ascii=False))
except ImportError:
    sys.exit(3)
except Exception:
    sys.exit(4)
