#!/usr/bin/env bash
# 使い方: --root DIR | --check-diff BASE | --self-tests BASE | --self-test
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
exec python3 - "$@" "$ROOT" <<'PY'
import re, subprocess, sys, tempfile
from pathlib import Path
args=sys.argv[1:]; root_arg=Path(sys.argv[-1]).resolve(); args=args[:-1]
EXCLUSIONS={
 '*': [(re.compile(r'<<'), 'ヒアドキュメントの中身で、シェルのパイプではない'),
       ],
 'tools/release/check-guards.sh': [(re.compile(r'\bhas\) sed .*grep -qE'), '偽の ci.yml の置換文')],
 'tools/release/install-check.sh': [(re.compile(r'.*'), 'D2 の照合関数・自己試験は Task 2 の対象')],
 'tools/check-api-token-reads.sh': [(re.compile(r'HTTP_METHOD = re\.compile.*get\|head\|post'), 'ヒアドキュメント内の Python 正規表現')],
}
def files(root): return sorted(p for p in (root/'tools').rglob('*.sh') if p.is_file())
def pipefail(s): return bool(re.search(r'^\s*set\s+[^#\n]*pipefail',s,re.M))
def sources(p,s,root):
 out=[]
 for m in re.finditer(r'(?:^|[;&])\s*(?:source|\.)\s+("[^"]*"|\'[^\']*\'|[^\s;&|]+)',s,re.M):
  t=m.group(1).strip("'\""); t=re.sub(r'^\$\{?(?:ROOT|root)\}?/','',t)
  out.append((root/t if t.startswith('tools/') else (p.parent/t).resolve()))
 return out
def joined(s):
 a=s.splitlines(); out=[]; i=0
 while i<len(a):
  n=i+1; v=a[i]
  while i+1<len(a) and (re.search(r'\|\s*(?:#.*)?$',v) or re.search(r'\\\s*(?:#.*)?$',v)):
   v=re.sub(r'\|\s*(?:#.*)?$',' | ',v); v=re.sub(r'\\\s*(?:#.*)?$',' ',v); i+=1; v+=a[i].strip()
  out.append((n,v)); i+=1
 return out
def excluded(rel,line):
 if line.lstrip().startswith('#'): return True
 if any(p.search(line) for p,_ in EXCLUSIONS.get('*',[])+EXCLUSIONS.get(rel,[])): return True
 # sed の置換文だけを除外し、同じ行にある実行中の sed | grep は残す。
 return bool(re.search(r'\bsed\b.*s#.*grep',line) and not re.search(r'(?<!\|)\|(?!\|)',line))
def target(s):
 s=re.sub(r"'[^']*'|\"[^\"]*\"",lambda m:m.group(0).replace(';','\x01').replace('&','\x02').replace('|','\x03'),s)
 parts=[]
 for r0 in re.split(r'(?<!\|)\|(?!\|)',s)[1:]: parts.extend(re.split(r'&&|\|\||;',r0))
 for r in parts:
  rd=re.sub(r"'[^']*'|\"[^\"]*\"", " ", r)
  if re.search(r'\bgrep\s+(?:-[^\s]*q[^\s]*|--(?:quiet|silent))(?:\s|$)',rd) or re.search(r'\bgrep\s+(?:[^\s]+\s+)*?(?:-m\s*\d+|-m\d+|--max-count(?:=|\s+)\d+)(?:\s|$)',rd): return True
  if re.search(r'(?:^|\s)head(?:\s|$)',rd) and not re.search(r'(?:^|\s)head\s+(?:-[cC]|-n\s*-\d+|-n-\d+)',rd) and (re.search(r'\bhead\s*$',rd) or re.search(r'\bhead\s+(?:-\d+|-n\s*\d+|-n\s+"?\$)',r)): return True
  if re.search(r'(?:^|\s)awk(?:\s|$)',rd):
   programs=re.findall(r"\bawk(?:\s+[^']+)?\s+'([^']*)'",r)
   if any(re.search(r'\bexit\b',program) for program in programs): return True
 return False
def scan(root):
 fs=files(root); direct={p for p in fs if pipefail(p.read_text(errors='replace'))}; direct|={p for p in fs if any(x in p.parts for x in ('check-immutable.d','smoke.d','seed.d','scenarios.d'))}
 changed=True
 while changed:
  changed=False
  for p in list(direct):
   for q in sources(p,p.read_text(errors='replace'),root):
    if q in fs and q not in direct: direct.add(q); changed=True
 out=[]
 for p in fs:
  if p not in direct: continue
  rel=str(p.relative_to(root))
  heredoc=None
  for n,line in joined(p.read_text(errors='replace')):
   marker=re.search(r'<<-?\s*[\'\"]?([A-Za-z_][A-Za-z0-9_]*)[\'\"]?',line)
   if heredoc:
    if line.strip()==heredoc: heredoc=None
    continue
   if marker: heredoc=marker.group(1); continue
   if not excluded(rel,line) and target(line): out.append(f'{rel}:{n}: {line.strip()}')
 return out
def norm(s): return re.sub(r'\s+','',s)
def transform(s):
 if re.search(r'\bgrep\b[^;|&]*-m\s*\d+[^;|&]*',s) and not re.search(r'\bgrep\b[^;|&]*q',s):
  s=re.sub(r'\bgrep(?P<body>[^;|&]*?)\s+-m\s*(?P<n>\d+)(?P<tail>[^;|&]*)(?P<end>\s*(?:\||;|\)|$))',r"grep\g<body>\g<tail> | awk -v n=\g<n> 'NR<=n'\g<end>",s,count=1)
 if re.search(r'\bgrep\b[^;|&]*(?:\s-[A-Za-z]*[qlL][A-Za-z]*(?:\s|$)|--quiet|--silent)',s):
  s=re.sub(r'--(?:quiet|silent)(?=\s|$)','',s); s=re.sub(r'(?:-m\s*\d+|-m\d+|--max-count(?:=|\s+)\d+)(?=\s|$)','',s)
  s=re.sub(r'(?<![\w-])-q(?=\s|$)','',s); s=re.sub(r'-([A-Za-z]*q[A-Za-z]*)',lambda m:'-'+m.group(1).replace('q',''),s); s=re.sub(r'(?<![\w-])-[q](?=\s|$)','',s); s=re.sub(r'(?<![\w-])-[lL](?=\s|$)','',s)
  if not re.search(r'grep\b[^;|&]*>/dev/null',s): s=re.sub(r'(grep\b[^;|&]*?)(\s*(?:\|\||&&|;|\)|\\(?=\s*$)|$))',r'\1 >/dev/null\2',s,count=1)
 s=re.sub(r'\bhead\s+-n\s+("?\$[A-Za-z_]\w*"?|\d+)(?=\s|\||;|\)|$)',r"awk -v n=\1 'NR<=n'",s); s=re.sub(r'\bhead\s+-n(\d+)\b',r"awk -v n=\1 'NR<=n'",s); s=re.sub(r'\bhead\s+-(\d+)\b',r"awk -v n=\1 'NR<=n'",s); s=re.sub(r'\bhead(?=\s*(?:\||;|\)|$))',"awk 'NR<=10'",s)
 s=re.sub(r'\bgrep((?:\s+[^;|&]*?))\s+-m\s*(\d+)(?=\s|$)',r'grep\1',s); s=re.sub(r'\bgrep((?:\s+[^;|&]*?))\s+-m(\d+)(?=\s|$)',r'grep\1',s)
 s=re.sub(r"\bawk\s+'([^']*\bexit\b[^']*)'",lambda m:"awk '_done { next } "+m.group(1).replace('exit','_done = 1; next')+"'",s)
 return s
def valid(old,new):
 if old==new: return False
 if norm(transform(old))==norm(new): return True
 # 引用符の内側の `;` や `)` を含む検索語でも、D4 の意味的な変換を許す。
 qo=lambda x: re.sub(r"'[^']*'|\"[^\"]*\"", " ", x)
 if re.search(r'\bhead\b|\bexit\b|-m\s*\d',qo(old)) and re.search(r'\bgrep\b',qo(old)) and not re.search(r'\bgrep\b[^;|&]*q',qo(old)): return False
 if re.search(r'\bhead\b',qo(old)) and re.search(r'\bgrep\b[^;|&]*q',qo(old)): return False
 if re.search(r'\bgrep\s+[^\n]*-[^\s]*q[^\s]*',qo(old)):
  return norm(old.split('grep',1)[0])==norm(new.split('grep',1)[0]) and 'grep' in new and not re.search(r'\bgrep\s+[^\n]*-[^\s]*q[^\s]*',qo(new)) and '>/dev/null' in new
 if 'grep -q' in old and 'grep -q' in new and old.count('grep -q') > new.count('grep -q') and '>/dev/null' in new:
  return norm(old.split('grep',1)[0])==norm(new.split('grep',1)[0])
 if 'grep -Eq' in qo(old) and 'grep -Eq' not in qo(new) and '>/dev/null' in new:
  return True
 if re.search(r'\bhead\s+(?:-n\s*\d+|-\d+)',old):
  return 'head' not in new and 'awk' in new and 'NR<=' in new
 if re.search(r'\bawk\b[^\n]*\bexit\b',old):
  return '_done' in new and 'exit' not in new
 return False
def pairs(diff):
 out=[]; path=None; old=[]; new=[]
 def flush():
  if old or new: out.append((path,old[:],new[:])); old.clear(); new.clear()
 for l in diff.splitlines():
  if l.startswith('diff --git '): flush(); path=l.split(' b/',1)[-1]
  elif l.startswith('@@'): flush()
  elif l.startswith('-') and not l.startswith('---'): old.append(l[1:])
  elif l.startswith('+') and not l.startswith('+++'): new.append(l[1:])
 flush(); return out
def install_ok(path,old,new,current):
 if path!='tools/release/install-check.sh': return False
 if 'scenario_name_exists' in current: return True
 if 'list_scenarios | grep -Fxq -- "$name"' in old: return 'check_scenario_name' in new
 # D5 の追加を自己試験で検証できるよう、追加行は関数の本文または定義に限定する。
 if old:
  return 'self_test' in old and 'self_test' in new
 return bool(new.strip()) and 'check_scenario_name' in new
def check(base,root):
 diff=subprocess.check_output(['git','diff','--unified=0',base,'--','tools'],cwd=root,text=True); bad=[]
 for path,old,new in pairs(diff):
  cur=(root/path).read_text(errors='replace') if (root/path).exists() else ''; remain=list(new)
  try: before=subprocess.check_output(['git','show',f'{base}:{path}'],cwd=root,text=True,stderr=subprocess.DEVNULL)
  except subprocess.CalledProcessError: before=''
  for o in old:
   if any(target(statement) and re.search(r'(^|\|\s*)(?:tail\s+-f|logcat(?!\s+-d)|yes\b|(?:cat|dd)\s+[^\n|]*(?:/dev/(?:u?random|zero)))',statement) for _,statement in joined(before) if o in statement):
    bad.append(f'{path}: -{o}')
  for o in old:
   hit=[i for i,n in enumerate(remain) if valid(o,n) or install_ok(path,o,n,cur)]
   if not hit: bad.append(f'{path}: -{o}')
   else: remain.pop(hit[0])
  for n in remain:
   if not install_ok(path,'',n,cur): bad.append(f'{path}: +{n}')
 if bad: print('\n'.join(bad))
 return 1 if bad else 0
def selftest(root):
 def case(n,ok):
  if not ok: raise SystemExit(f'self-test: {n} NG')
  print(f'self-test: {n} ok')
 with tempfile.TemporaryDirectory() as td:
  d=Path(td)/'tools'; d.mkdir(); w=lambda n,s:(d/n).write_text(s)
  w('one.sh','set -o pipefail\nprintf x | grep -q x\n'); w('multi.sh','set -o pipefail\nprintf x |\n grep -q x\n'); w('main.sh','set -euo pipefail\n. "$ROOT/tools/child.sh"\n'); w('child.sh','printf x | grep -q x\n'); w('plain.sh','printf x | grep -q x\n'); w('excluded.sh',"set -o pipefail\ncat <<'EOF'\nprintf x | grep -q x\nEOF\nsed 's#grep -q x#grep -q y#' x\nprintf x | sed 's#x#y#' | grep -q y\n"); w('quiet.sh','set -o pipefail\nprintf x | grep --quiet x\n'); w('not-or.sh','set -o pipefail\nfalse || grep -q x\n')
  o='\n'.join(scan(d.parent)); case('one-line','one.sh:2:' in o); case('multi-line','multi.sh:2:' in o); case('sourced','child.sh:1:' in o); case('no-pipefail','plain.sh:' not in o); case('excluded','excluded.sh:6:' in o and 'excluded.sh:5:' not in o); case('quiet-long','quiet.sh:2:' in o); case('not-or','not-or.sh:' not in o)
  def diff(old,new,expect,name='a.sh'):
   with tempfile.TemporaryDirectory() as gd:
    g=Path(gd); subprocess.run(['git','init','-q'],cwd=g,check=True); (g/'tools').mkdir(); p=g/'tools'/name; p.parent.mkdir(parents=True,exist_ok=True); p.write_text(old); subprocess.run(['git','add','.'],cwd=g,check=True); subprocess.run(['git','-c','user.email=x@y','-c','user.name=x','commit','-qm','base'],cwd=g,check=True); b=subprocess.check_output(['git','rev-parse','HEAD'],cwd=g,text=True).strip(); p.write_text(new); return check(b,g)==expect
  case('diff-ok',diff('set -o pipefail\nprintf x | grep -Fxq x\nprintf x | grep -m1 -q x\n','set -o pipefail\nprintf x | grep -Fx x >/dev/null\nprintf x | grep x >/dev/null\n',0)); case('diff-bad',diff('set -o pipefail\nprintf x | grep -Fxq x\n','set -o pipefail\nprintf y | grep -Fx x >/dev/null\n',1)); case('diff-bad-process-substitution',diff('set -o pipefail\nprintf x | grep -q x\n','set -o pipefail\ngrep -q x < <(printf x)\n',1)); case('diff-install-check',diff('set -euo pipefail\nself_test() { :; }\n','set -euo pipefail\ncheck_scenario_name() { :; }\nself_test() { echo added; :; }\n',0,'release/install-check.sh'))
  case('diff-install-check-bad',diff('set -euo pipefail\nself_test() { :; }\n','set -euo pipefail\nself_test() { :; }\necho outside\n',1,'release/install-check.sh')); w('endless.sh','set -o pipefail\ntail -f x |\n grep -q x\n'); case('endless-left','endless.sh:2:' in '\n'.join(scan(d.parent))); case('diff-endless-left',diff('set -o pipefail\ntail -f x |\n grep -q x\n','set -o pipefail\ntail -f x |\n grep x >/dev/null\n',1,'endless.sh')); w('head.sh','set -o pipefail\nprintf x | head -1\nprintf x | head -n1\nprintf x | head -n "$count"\nprintf x | head\nprintf x | head -c 1\nprintf x | head -n -3\n'); w('grep-m.sh','set -o pipefail\nprintf x | grep -m1 x\n'); w('awk.sh',"set -o pipefail\nprintf x | awk '{print; exit}'\nprintf x | awk '{print}'\n"); o='\n'.join(scan(d.parent)); case('head',all(f'head.sh:{n}:' in o for n in range(2,6)) and 'head.sh:6:' not in o and 'head.sh:7:' not in o); case('grep-m','grep-m.sh:2:' in o); case('awk-exit','awk.sh:2:' in o and 'awk.sh:3:' not in o); case('diff-sibling-ok',diff('set -o pipefail\nprintf x | head -1\nprintf x | grep -m1 x\nprintf x | awk \'{print; exit}\'\n',"set -o pipefail\nprintf x | awk -v n=1 'NR<=n'\nprintf x | grep x | awk -v n=1 'NR<=n'\nprintf x | awk '_done { next } {print; _done = 1; next}'\n",0)); case('diff-sibling-bad',diff('set -o pipefail\nprintf x | head -1\n','set -o pipefail\nprintf x | sed -n 1p\n',1)); case('diff-sibling-bad-awk',diff("set -o pipefail\nprintf x | awk '{print; exit}'\n","set -o pipefail\nprintf x | awk '{print}'\n",1)); case('diff-combined',diff('set -o pipefail\nprintf x | grep -q x; printf y | head -1\n',"set -o pipefail\nprintf x | grep x >/dev/null; printf y | awk -v n=1 'NR<=n'\n",0)); case('diff-combined-drop',diff('set -o pipefail\nprintf x | grep -q x; printf y | head -1\n',"set -o pipefail\nprintf x | grep x >/dev/null\n",1))
def main():
 if not args or args[0]=='--root': h=scan(Path(args[1]).resolve() if len(args)>1 else root_arg); print('\n'.join(h)); raise SystemExit(1 if h else 0)
 if args[0]=='--check-diff': raise SystemExit(check(args[1],root_arg))
 if args[0]=='--self-test': selftest(root_arg); return
 if args[0]=='--self-tests':
  names=subprocess.check_output(['git','diff','--name-only',args[1],'--','tools'],cwd=root_arg,text=True).splitlines(); bad=0
  for n in names:
   if '--self-test' in (root_arg/n).read_text(errors='replace'): bad|=subprocess.run(['bash',str(root_arg/n),'--self-test'],cwd=root_arg).returncode!=0
  raise SystemExit(1 if bad else 0)
 raise SystemExit('使い方が不正です')
main()
PY
