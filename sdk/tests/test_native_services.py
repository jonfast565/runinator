"""Shared C-backed SDK services interoperate with the worker's versioned protocol."""
import json
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT=Path(__file__).resolve().parents[2]

class NativeServicesTests(unittest.TestCase):
    def test_events_artifacts_rpc_deadlines_and_cancellation(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary)
            flags=subprocess.check_output(['pkg-config','--cflags','--libs','json-c'],text=True).split()
            binary=root/'services'
            subprocess.run(['gcc','-std=c17','-Wall','-Wextra','-Werror',str(ROOT/'sdk/native/tests/services.c'),str(ROOT/'sdk/native/runinator.c'),*flags,'-o',str(binary)],check=True)
            process=subprocess.Popen([str(binary),str(root)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            frames=[]
            for line in process.stdout:
                frame=json.loads(line)
                self.assertEqual(frame['protocol'],1)
                frames.append(frame)
                if frame['kind']=='host_request':
                    self.assertRegex(frame['id'],r'^[a-f0-9]{32}$')
                    self.assertEqual(frame['argv'],['printf','ok'])
                    target=root/f"host-{frame['id']}.json"
                    partial=target.with_suffix('.partial')
                    partial.write_text(json.dumps({'protocol':1,'kind':'host_response','id':frame['id'],'result':{'stdout':'ok','stderr':'','status':0}}))
                    partial.replace(target)
            self.assertEqual(process.wait(timeout=10),0,process.stderr.read())
            process.stdout.close()
            process.stderr.close()
            self.assertEqual([frame['event']['type'] for frame in frames if frame['kind']=='event'],['message','progress','artifact'])
            self.assertEqual((root/'artifacts/data.bin').read_bytes(),bytes([0,255]))
