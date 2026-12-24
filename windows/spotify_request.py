"""Bounded HTTPS metadata requests; credentials arrive on stdin, never argv."""
import json
import os
import threading
import sys
import urllib.error
import urllib.parse
import urllib.request

LIMIT = 4 * 1024 * 1024

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None

def perform(message, opener=None):
    target = urllib.parse.urlsplit(message['url'])
    if target.scheme != 'https' or target.hostname not in ('api.spotify.com', 'accounts.spotify.com') or target.username or target.password or target.port not in (None, 443):
        raise ValueError('Invalid endpoint')
    method = message['method']
    headers = {}
    data = None
    if method == 'TOKEN':
        method = 'POST'
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
        data = message['input'].encode('utf-8')
    else:
        key, value = message['input'].split(':', 1)
        if key.lower() != 'authorization' or '\r' in value or '\n' in value:
            raise ValueError('Invalid authorization header')
        headers['Authorization'] = value.strip()
        if message.get('body') is not None:
            headers['Content-Type'] = 'application/json'
            data = json.dumps(message['body'], ensure_ascii=False).encode('utf-8')
    request = urllib.request.Request(message['url'], data=data, headers=headers, method=method)
    opener = opener or urllib.request.build_opener(NoRedirect())
    try:
        response = opener.open(request, timeout=18)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        body = response.read(LIMIT + 1)
        if len(body) > LIMIT:
            raise ValueError('Response too large')
        return {'status':response.code, 'wait':response.headers.get('Retry-After',''), 'body':body.decode('utf-8')}

if __name__ == '__main__':
    guard = threading.Timer(25, lambda: os._exit(1))
    guard.daemon = True
    guard.start()
    try:
        message = json.loads(sys.stdin.buffer.read(LIMIT + 1))
        print(json.dumps(perform(message), ensure_ascii=True))
    except Exception:
        sys.exit(1)  # Never log credentials or server responses.
