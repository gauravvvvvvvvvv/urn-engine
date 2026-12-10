#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Controlled two-origin browser capability probe; never visits external sites."""
import argparse
import hashlib
import json
import os
import subprocess
import threading
import unittest
import urllib.request
import urllib.error
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

TESTS = ('cors-allow','cors-deny','origin-storage','indexeddb','wasm','webgl','webrtc-data','service-worker-registration')
HTML = r'''<!doctype html><meta charset="utf-8"><title>URN compatibility pending</title>
<pre id="output">Running controlled checks</pre><canvas id="gl" width="4" height="4"></canvas>
<script>
const other = __OTHER__, result = {};
const check = (ok, msg) => { if (!ok) throw Error(msg); };
const deadline = (p, ms=10000) => Promise.race([p,new Promise((_,reject)=>setTimeout(()=>reject(Error('timeout')),ms))]);
async function test(name, available, fn) {
  if (!available) {result[name]={status:'UNSUPPORTED'}; return;}
  try {await deadline(Promise.resolve().then(fn));result[name]={status:'PASS'};}
  catch(e){result[name]={status:'FAIL',detail:String(e).slice(0,300)};}
}
async function run(){
 await test('cors-allow',!!window.fetch,async()=>{let r=await fetch(other+'/allow');check(await r.text()==='fixture','response');});
 await test('cors-deny',!!window.fetch,async()=>{let denied=false;try{await fetch(other+'/deny');}catch(e){denied=true;}check(denied,'cross-origin response exposed');});
 await test('origin-storage',!!window.localStorage,async()=>{
   localStorage.setItem('urn_probe','primary');
   try {await new Promise((resolve,reject)=>{const frame=document.createElement('iframe');
     const handler=e=>{if(e.origin===other && e.source===frame.contentWindow){window.removeEventListener('message',handler);frame.remove();e.data==='isolated'?resolve():reject(Error('storage leaked'));}};
     window.addEventListener('message',handler);frame.src=other+'/frame';document.body.append(frame);});}
   finally {localStorage.removeItem('urn_probe');}
 });
 await test('indexeddb',!!window.indexedDB,async()=>{
   const name='urn-compat-'+Date.now();let db;
   const req=request=>new Promise((resolve,reject)=>{request.onsuccess=()=>resolve(request.result);request.onerror=()=>reject(Error('IDB request failed'));});
   try {let open=indexedDB.open(name,1);open.onupgradeneeded=()=>open.result.createObjectStore('values');db=await req(open);
     let tx=db.transaction('values','readwrite');let done=new Promise((resolve,reject)=>{tx.oncomplete=resolve;tx.onabort=()=>reject(Error('IDB aborted'));});tx.objectStore('values').put('fixture','key');await done;db.close();db=await req(indexedDB.open(name,1));check(await req(db.transaction('values').objectStore('values').get('key'))==='fixture','IDB data mismatch');}
   finally {if(db)db.close();indexedDB.deleteDatabase(name);}
 });
 await test('wasm',!!window.WebAssembly,async()=>{let m=await WebAssembly.instantiate(new Uint8Array([0,97,115,109,1,0,0,0]));check(!!m.instance,'missing instance');});
 await test('webgl',!!window.WebGLRenderingContext,()=>{let gl=document.querySelector('#gl').getContext('webgl');check(!!gl,'no GL context');gl.clearColor(1,0,0,1);gl.clear(gl.COLOR_BUFFER_BIT);let p=new Uint8Array(4);gl.readPixels(0,0,1,1,gl.RGBA,gl.UNSIGNED_BYTE,p);check(p.join(',')==='255,0,0,255'&&gl.getError()===gl.NO_ERROR,'pixel mismatch');});
 await test('webrtc-data',!!window.RTCPeerConnection,async()=>{
   const a=new RTCPeerConnection({iceServers:[]}),b=new RTCPeerConnection({iceServers:[]});
   const qa=[],qb=[];a.onicecandidate=e=>{if(e.candidate)qa.push(e.candidate);};b.onicecandidate=e=>{if(e.candidate)qb.push(e.candidate);};
   let timer;
   try {const message=new Promise((resolve,reject)=>{b.ondatachannel=e=>{e.channel.onmessage=m=>m.data==='urn-probe'?resolve():reject(Error('message mismatch'));};});
     const ch=a.createDataChannel('fixture');ch.onopen=()=>ch.send('urn-probe');
     await a.setLocalDescription(await a.createOffer());await b.setRemoteDescription(a.localDescription);await b.setLocalDescription(await b.createAnswer());await a.setRemoteDescription(b.localDescription);
     const errors=new Promise((_,reject)=>{timer=setInterval(()=>{for(const c of qa.splice(0))b.addIceCandidate(c).catch(reject);for(const c of qb.splice(0))a.addIceCandidate(c).catch(reject);},50);});
     await deadline(Promise.race([message,errors]),7000);}
   finally {clearInterval(timer);a.close();b.close();}
 });
 await test('service-worker-registration',!!navigator.serviceWorker,async()=>{
   const scope=location.origin+'/sw/';let registration;
   try {
     registration=await navigator.serviceWorker.register('/sw/worker.js',{scope:'/sw/'});
     check(registration.scope===scope,'registration scope mismatch');
     const found=await navigator.serviceWorker.getRegistration(scope+'page');
     check(found&&found.scope===scope,'registration not discoverable');
     check(await registration.unregister(),'unregister failed');
     registration=null;
   } finally {if(registration)await registration.unregister();}
 });
 document.querySelector('#output').textContent=JSON.stringify(result,null,2);document.title='URN compatibility results';
 await fetch('/report',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(result)});
}
run().catch(e=>{document.querySelector('#output').textContent=String(e);});
</script>'''


class Probe:
    def __init__(self):
        self.report = None
        self.event = threading.Event()
        self.counts = {'allow':0,'deny':0,'frame':0}
        self.lock = threading.Lock()
        probe = self
        class Handler(BaseHTTPRequestHandler):
            def reply(self, body, kind='text/plain', cors=False):
                body = body.encode()
                self.send_response(200);self.send_header('Content-Type',kind)
                self.send_header('Cache-Control','no-store');self.send_header('Content-Length',str(len(body)))
                if cors:self.send_header('Access-Control-Allow-Origin',probe.primary)
                self.end_headers();self.wfile.write(body)
            def do_GET(self):
                if self.server is probe.a and self.path=='/':
                    self.reply(HTML.replace('__OTHER__',json.dumps(probe.secondary)), 'text/html; charset=utf-8')
                elif self.server is probe.a and self.path=='/sw/worker.js':
                    self.reply('self.addEventListener("message",function(){});', 'application/javascript')
                elif self.server is probe.b and self.path in ('/allow','/deny','/frame'):
                    key=self.path[1:]
                    with probe.lock:probe.counts[key]+=1
                    if key=='frame':self.reply('<script>parent.postMessage(localStorage.getItem("urn_probe")===null?"isolated":"leaked",'+json.dumps(probe.primary)+')</script>','text/html')
                    else:self.reply('fixture',cors=key=='allow')
                else:self.send_error(404)
            def do_POST(self):
                if self.server is not probe.a or self.path!='/report' or self.headers.get('Origin')!=probe.primary:
                    self.send_error(403);return
                try:
                    n=int(self.headers.get('Content-Length','0'))
                    if not 0<n<=16384:raise ValueError('length')
                    data=json.loads(self.rfile.read(n))
                    if set(data)!=set(TESTS) or any(not isinstance(v,dict) or v.get('status') not in ('PASS','FAIL','UNSUPPORTED') or set(v)-{'status','detail'} or not isinstance(v.get('detail',''),str) or len(v.get('detail',''))>300 for v in data.values()):raise ValueError('report')
                    with probe.lock:
                        if probe.report is not None:raise ValueError('duplicate report')
                        probe.report=data
                    self.reply('accepted');probe.event.set()
                except (ValueError,TypeError,KeyError):self.send_error(400)
            def log_message(self,*args):pass
        self.a=ThreadingHTTPServer(('127.0.0.1',0),Handler)
        self.b=ThreadingHTTPServer(('127.0.0.1',0),Handler)
        self.primary=f'http://127.0.0.1:{self.a.server_port}'
        self.secondary=f'http://127.0.0.1:{self.b.server_port}'
        self.threads=[threading.Thread(target=s.serve_forever,daemon=True) for s in (self.a,self.b)]
        for t in self.threads:t.start()
    def close(self):
        for s in (self.a,self.b):s.shutdown();s.server_close()
        for t in self.threads:t.join()


class ServerTests(unittest.TestCase):
    def test_routes_and_report_validation(self):
        probe=Probe()
        try:
            with urllib.request.urlopen(probe.primary+'/',timeout=3) as response:
                self.assertIn(probe.secondary,response.read().decode())
            with urllib.request.urlopen(probe.primary+'/sw/worker.js',timeout=3) as response:
                self.assertEqual(response.headers['Content-Type'],'application/javascript')
                self.assertIn(b'addEventListener',response.read())
            with urllib.request.urlopen(probe.secondary+'/allow',timeout=3) as response:
                self.assertEqual(response.headers['Access-Control-Allow-Origin'],probe.primary)
                self.assertEqual(response.read(),b'fixture')
            with urllib.request.urlopen(probe.secondary+'/deny',timeout=3) as response:
                self.assertIsNone(response.headers.get('Access-Control-Allow-Origin'))
            def post(data,origin):
                request=urllib.request.Request(probe.primary+'/report',data=json.dumps(data).encode(),headers={'Origin':origin,'Content-Type':'application/json'})
                return urllib.request.urlopen(request,timeout=3)
            with self.assertRaises(urllib.error.HTTPError) as error:post({},probe.primary)
            self.assertEqual(error.exception.code,400)
            report={name:{'status':'PASS'} for name in TESTS}
            with self.assertRaises(urllib.error.HTTPError) as error:post(report,probe.secondary)
            self.assertEqual(error.exception.code,403)
            with post(report,probe.primary) as response:self.assertEqual(response.read(),b'accepted')
            self.assertTrue(probe.event.wait(1));self.assertEqual(probe.report,report)
            with self.assertRaises(urllib.error.HTTPError) as error:post(report,probe.primary)
            self.assertEqual(error.exception.code,400)
        finally:probe.close()


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--exe',type=Path)
    p.add_argument('--output',type=Path);p.add_argument('--self-test',action='store_true')
    p.add_argument('--multiprocess',action='store_true');args=p.parse_args()
    if args.self_test:
        return 0 if unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(ServerTests)).wasSuccessful() else 1
    if not args.exe or not args.output:p.error('--exe and --output required')
    exe=args.exe.resolve();probe=Probe();proc=None
    env=os.environ.copy()
    for key in ('URN_SESSION_FILE','URN_LIBRARY_FILE','URN_SITE_PROFILE_DIR','URN_ADBLOCK_FILTERS',
                'URN_DOCUMENT_INSPECTOR','URN_STABLE_TAB_HOST','URN_EXPERIMENTAL_MULTIPROCESS'):env.pop(key,None)
    if args.multiprocess:env['URN_EXPERIMENTAL_MULTIPROCESS']='1'
    try:
        with exe.open('rb') as f:binary_hash=hashlib.file_digest(f,'sha256').hexdigest()
        proc=subprocess.Popen([str(exe),probe.primary+'/'],cwd=exe.parent,env=env)
        end=time.monotonic()+100
        while not probe.event.wait(.2):
            if proc.poll() is not None or time.monotonic()>=end:raise RuntimeError('fixture did not return report')
        with args.output.open('x',encoding='utf-8') as f:
            json.dump({'binary_sha256':binary_hash,'scope':'synthetic loopback only','multiprocess_requested':args.multiprocess,'results':probe.report,'server_requests':probe.counts},f,indent=2)
        return 0 if all(v['status']=='PASS' for v in probe.report.values()) and all(probe.counts.values()) else 1
    finally:
        try:
            if proc is not None and proc.poll() is None:
                proc.terminate()
                try:proc.wait(timeout=15)
                except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=10)
        finally:probe.close()

if __name__=='__main__':raise SystemExit(main())
