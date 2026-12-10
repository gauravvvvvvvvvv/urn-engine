#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Controlled foreground URN endurance workload and process-tree evidence."""
import argparse
import hashlib
import json
import os
import secrets
import subprocess
import threading
import time
import unittest
import urllib.request
import urllib.error
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HTML = b'''<!doctype html><meta charset="utf-8"><title>URN endurance pending</title>
<style>main{display:grid;grid-template-columns:repeat(16,1fr);gap:2px}span{padding:6px;background:#21aa79}</style><main></main>
<script>
let sequence=0;const main=document.querySelector('main');
async function tick(){
 const next=sequence+1, fragment=document.createDocumentFragment();
 for(let i=0;i<256;i++){const n=document.createElement('span');n.textContent=String(next+i);fragment.append(n);}
 main.replaceChildren(fragment);
 await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
 const sum=Array.from(main.children).reduce((s,n)=>s+Number(n.textContent),0);
 const response=await fetch('heartbeat',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({sequence:next,count:main.children.length,sum})});
 if(!response.ok)throw Error('heartbeat rejected');
 sequence=next;document.title='URN endurance '+sequence;setTimeout(()=>tick().catch(fail),500);
}
function fail(e){document.title='URN endurance FAIL '+String(e);}
tick().catch(fail);
</script>'''


class Fixture:
    def __init__(self):
        self.token = secrets.token_hex(16)
        self.sequence = 0
        self.first = self.last = None
        self.lock = threading.Lock()
        fixture = self
        class Handler(BaseHTTPRequestHandler):
            def setup(self):
                super().setup(); self.connection.settimeout(3)
            def do_GET(self):
                if self.path != '/'+fixture.token+'/':
                    self.send_error(404); return
                self.send_response(200); self.send_header('Content-Type','text/html; charset=utf-8')
                self.send_header('Cache-Control','no-store'); self.send_header('Content-Length',str(len(HTML)))
                self.end_headers(); self.wfile.write(HTML)
            def do_POST(self):
                if self.path != '/'+fixture.token+'/heartbeat' or self.headers.get('Origin') != fixture.origin:
                    self.send_error(403); return
                try:
                    n=int(self.headers.get('Content-Length','0'))
                    if not 0<n<=1024: raise ValueError('length')
                    value=json.loads(self.rfile.read(n))
                    if not isinstance(value,dict) or set(value)!={'sequence','count','sum'} or any(type(v) is not int for v in value.values()): raise ValueError('schema')
                    with fixture.lock:
                        seq=fixture.sequence+1
                        if value != {'sequence':seq,'count':256,'sum':256*seq+32640}: raise ValueError('heartbeat data')
                        now=time.monotonic(); fixture.sequence=seq; fixture.last=now
                        if fixture.first is None: fixture.first=now
                    self.send_response(204); self.end_headers()
                except (ValueError,TypeError): self.send_error(400)
            def log_message(self,*args): pass
        self.server=ThreadingHTTPServer(('127.0.0.1',0),Handler)
        self.origin=f'http://127.0.0.1:{self.server.server_port}'
        self.url=self.origin+'/'+self.token+'/'
        self.thread=threading.Thread(target=self.server.serve_forever,daemon=True); self.thread.start()
    def state(self):
        with self.lock: return self.sequence,self.first,self.last
    def close(self):
        self.server.shutdown(); self.server.server_close(); self.thread.join()


def process_sample(root, psutil):
    rows=[]; missing=0
    for process in [root,*root.children(recursive=True)]:
        try:
            with process.oneshot():
                identity=(process.pid,process.create_time())
                mem=process.memory_info(); cpu=process.cpu_times()
                rows.append({'pid':identity[0],'created':identity[1],'rss':mem.rss,
                    'private':getattr(mem,'private',None),'cpu_seconds':cpu.user+cpu.system})
        except (psutil.NoSuchProcess,psutil.AccessDenied): missing+=1
    return {'processes':rows,'missing':missing}


def totals(sample):
    rows=sample['processes']
    private=[r['private'] for r in rows]
    return {'process_count':len(rows),'summed_rss_bytes_not_unique':sum(r['rss'] for r in rows),
        'private_bytes':sum(private) if private and not sample['missing'] and all(v is not None for v in private) else None}


def close_window(pid):
    import ctypes
    from ctypes import wintypes
    user=ctypes.WinDLL('user32',use_last_error=True)
    callback=ctypes.WINFUNCTYPE(wintypes.BOOL,wintypes.HWND,wintypes.LPARAM)
    user.EnumWindows.argtypes=[callback,wintypes.LPARAM]; user.EnumWindows.restype=wintypes.BOOL
    user.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
    user.IsWindowVisible.argtypes=[wintypes.HWND]; user.IsWindowVisible.restype=wintypes.BOOL
    user.GetDlgItem.argtypes=[wintypes.HWND,ctypes.c_int]; user.GetDlgItem.restype=wintypes.HWND
    user.PostMessageW.argtypes=[wintypes.HWND,wintypes.UINT,wintypes.WPARAM,wintypes.LPARAM]; user.PostMessageW.restype=wintypes.BOOL
    found=[]
    @callback
    def visit(hwnd,_):
        owner=wintypes.DWORD(); user.GetWindowThreadProcessId(hwnd,ctypes.byref(owner))
        if owner.value==pid and user.IsWindowVisible(hwnd) and user.GetDlgItem(hwnd,9):
            found.append(hwnd)
        return True
    user.EnumWindows(visit,0)
    return len(found)==1 and bool(user.PostMessageW(found[0],0x10,0,0))


def run(exe, seconds, interval, max_gap, mode):
    if os.name!='nt': raise RuntimeError('Windows browser endurance requires Windows')
    import psutil
    fixture=Fixture(); proc=None; seen=set(); start=time.monotonic()
    report={'scope':'foreground synthetic workload; RSS sum is not unique memory','samples':[], 'error':None,
            'requested_seconds':seconds,'process_mode_requested':mode,'graceful_exit':False,'leaked_observed_children':[]}
    try:
        with exe.open('rb') as f:report['executable_sha256']=hashlib.file_digest(f,'sha256').hexdigest()
        env=os.environ.copy()
        for name in ('URN_SESSION_FILE','URN_LIBRARY_FILE','URN_SITE_PROFILE_DIR','URN_ADBLOCK_FILTERS','URN_EXPERIMENTAL_MULTIPROCESS'):env.pop(name,None)
        if mode=='multi':env['URN_EXPERIMENTAL_MULTIPROCESS']='1'
        proc=subprocess.Popen([str(exe),fixture.url],cwd=exe.parent,env=env)
        root=psutil.Process(proc.pid)
        while fixture.state()[1] is None:
            if proc.poll() is not None or time.monotonic()-start>60:raise RuntimeError('browser failed to start workload')
            time.sleep(.1)
        first=fixture.state()[1]; previous=0
        while True:
            now=time.monotonic(); seq,_,last=fixture.state()
            if proc.poll() is not None:raise RuntimeError('browser exited during endurance')
            if now-last>max_gap:raise RuntimeError('render/script heartbeat stalled')
            sample=process_sample(root,psutil)
            for row in sample['processes']:
                if row['pid']!=proc.pid:seen.add((row['pid'],row['created']))
            report['samples'].append({'elapsed_seconds':now-first,'heartbeat':seq,'heartbeat_advanced':seq>previous,**totals(sample),**sample})
            previous=seq
            if now-first>=seconds:break
            time.sleep(interval)
        report['heartbeats']=fixture.state()[0]
        if not close_window(proc.pid):raise RuntimeError('could not identify a unique owned visible browser window')
        report['graceful_exit']=proc.wait(timeout=30)==0
        if not report['graceful_exit']:raise RuntimeError('browser did not shut down cleanly')
    except Exception as error:
        report['error']=str(error)
    finally:
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=15)
            except subprocess.TimeoutExpired:proc.kill();proc.wait(timeout=10)
        fixture.close()
        deadline=time.monotonic()+10
        while True:
            remaining=[]
            for pid,created in seen:
                try:
                    p=psutil.Process(pid)
                    if p.create_time()==created and p.is_running():remaining.append(pid)
                except psutil.NoSuchProcess:pass
                except psutil.AccessDenied:remaining.append(pid)
            if not remaining or time.monotonic()>=deadline:break
            time.sleep(.2)
        report['leaked_observed_children']=remaining
    samples=report['samples']
    if samples:
        first,last=samples[0]['private_bytes'],samples[-1]['private_bytes']
        report['private_bytes_delta']=last-first if first is not None and last is not None else None
    report['passed']=report['error'] is None and report['graceful_exit'] and not report['leaked_observed_children'] and len(samples)>1 and (mode!='multi' or bool(seen))
    return report


class Tests(unittest.TestCase):
    def test_heartbeat_protocol(self):
        fixture=Fixture()
        try:
            with urllib.request.urlopen(fixture.url,timeout=3) as response:self.assertIn(b'requestAnimationFrame',response.read())
            def send(value,origin=None):
                request=urllib.request.Request(fixture.url+'heartbeat',data=json.dumps(value).encode(),headers={'Origin':origin or fixture.origin,'Content-Type':'application/json'})
                return urllib.request.urlopen(request,timeout=3)
            first={'sequence':1,'count':256,'sum':32896}
            with self.assertRaises(urllib.error.HTTPError):send(first,'http://127.0.0.1:1')
            with self.assertRaises(urllib.error.HTTPError):send({**first,'sum':0})
            with send(first) as response:self.assertEqual(response.status,204)
            with self.assertRaises(urllib.error.HTTPError):send(first)
            with send({'sequence':2,'count':256,'sum':33152}) as response:self.assertEqual(response.status,204)
            self.assertEqual(fixture.state()[0],2)
        finally:fixture.close()

    def test_private_memory_not_fabricated(self):
        s={'processes':[{'rss':100,'private':30},{'rss':100,'private':40}],'missing':0}
        self.assertEqual(totals(s),{'process_count':2,'summed_rss_bytes_not_unique':200,'private_bytes':70})
        self.assertIsNone(totals({**s,'missing':1})['private_bytes'])
        self.assertIsNone(totals({'processes':[{'rss':100,'private':None}],'missing':0})['private_bytes'])


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--exe',type=Path);p.add_argument('--output',type=Path)
    p.add_argument('--seconds',type=int,default=1800);p.add_argument('--interval',type=int,default=5);p.add_argument('--max-gap',type=int,default=15)
    p.add_argument('--mode',choices=('single','multi'),default='multi');p.add_argument('--self-test',action='store_true');args=p.parse_args()
    if args.self_test:return 0 if unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful() else 1
    if not args.exe or not args.output or not 60<=args.seconds<=86400 or not 1<=args.interval<=30 or not args.interval<args.max_gap<=60:p.error('exe/output and valid duration/sample interval/max gap required')
    with args.output.open('x',encoding='utf-8') as out:
        report=run(args.exe.resolve(),args.seconds,args.interval,args.max_gap,args.mode)
        json.dump(report,out,indent=2);out.write('\n')
    print('Endurance passed:',report['passed']);return int(not report['passed'])

if __name__=='__main__':raise SystemExit(main())
