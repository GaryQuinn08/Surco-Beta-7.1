import importlib.util
import io
from pathlib import Path
import unittest
import urllib.error

spec = importlib.util.spec_from_file_location('request',Path(__file__).parents[1]/'spotify_request.py')
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class Response(io.BytesIO):
    code = 200
    headers = {}

class Opener:
    def __init__(self,response):self.response=response;self.request=None
    def open(self,request,timeout):
        self.request=request
        if isinstance(self.response,Exception):raise self.response
        return self.response

class RequestTests(unittest.TestCase):
    def test_preserves_unicode_and_authorization(self):
        response=Response('{"name":"日本語"}'.encode())
        opener=Opener(response)
        result=module.perform(dict(url='https://api.spotify.com/v1/playlists/test',method='POST',input='Authorization: Bearer synthetic',body={'name':'日本語'}),opener)
        self.assertIn('日本語',result['body'])
        self.assertIn('日本語',opener.request.data.decode())
        self.assertEqual(opener.request.get_header('Authorization'),'Bearer synthetic')
    def test_rate_limit_preserved(self):
        error=urllib.error.HTTPError('https://api.spotify.com',429,'wait',{'Retry-After':'42'},io.BytesIO(b'{}'))
        result=module.perform(dict(url='https://api.spotify.com/v1/me',method='GET',input='Authorization: Bearer synthetic'),Opener(error))
        self.assertEqual((result['status'],result['wait']),(429,'42'))
    def test_does_not_follow_redirects(self):
        self.assertIsNone(module.NoRedirect().redirect_request(None,None,302,'',{},'https://other.example'))
    def test_rejects_oversized_response(self):
        with self.assertRaises(ValueError):module.perform(dict(url='https://api.spotify.com/v1/me',method='GET',input='Authorization: Bearer synthetic'),Opener(Response(b'x'*(module.LIMIT+1))))
    def test_rejects_other_hosts_and_unencrypted_requests(self):
        for url in ['http://api.spotify.com/v1/me','https://evil.example','https://secret@api.spotify.com/v1/me']:
            with self.assertRaises(ValueError):module.perform(dict(url=url,method='GET',input='Authorization: Bearer synthetic'),Opener(Response(b'{}')))
    def test_token_post_form(self):
        opener=Opener(Response(b'{}'))
        module.perform(dict(url='https://accounts.spotify.com/api/token',method='TOKEN',input='grant_type=authorization_code&code=synthetic'),opener)
        self.assertEqual(opener.request.method,'POST')
        self.assertEqual(opener.request.get_header('Content-type'),'application/x-www-form-urlencoded')
        self.assertIsNone(opener.request.get_header('Authorization'))

if __name__=='__main__':unittest.main()
