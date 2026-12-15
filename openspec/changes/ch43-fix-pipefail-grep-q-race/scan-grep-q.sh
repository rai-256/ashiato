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
TOK=re.compile(r"""(?:'[^']*'|"(?:\\.|[^"\\])*"|\\.|[^\s'"|&;)\\])+""")
def grep_spans(s):
 # 引用符の外にある grep の命令ごとに、その引数の終わり（| || && ; ) 行末）までの範囲を返す。
 out=[]; i=0; n=len(s); q=None
 while i<n:
  c=s[i]
  if q:
   if c=='\\' and q=='"': i+=2; continue
   if c==q: q=None
   i+=1; continue
  if c in '\'"': q=c; i+=1; continue
  m=re.match(r'grep(?=\s|$)',s[i:]) if (i==0 or s[i-1] in ' \t(;&|{!') else None
  if m:
   j=i+4
   while j<n:
    t=TOK.match(s,j) if not s[j].isspace() else None
    if s[j].isspace(): j+=1; continue
    if t: j=t.end(); continue
    break
   out.append((i,j)); i=j; continue
  i+=1
 return out
def rewrite_grep(seg):
 toks=TOK.findall(seg)[1:]; quiet=any(re.fullmatch(r'-[A-Za-z]*q[A-Za-z]*|--quiet|--silent',t) for t in toks)
 keep=[]; mval=None; i=0; opts=True; redirect=False
 while i<len(toks):
  t=toks[i]
  if re.match(r'(?:1?>|&>)',t): redirect=True
  if opts and t=='--': opts=False
  elif opts and t in ('-e','-f'): keep+= [t,toks[i+1]]; i+=2; continue
  elif opts and re.fullmatch(r'-m|--max-count',t): mval=toks[i+1]; i+=2; continue
  elif opts and re.fullmatch(r'-m\d+|--max-count=\d+',t): mval=re.sub(r'\D','',t); i+=1; continue
  elif opts and t in ('--quiet','--silent'): i+=1; continue
  elif opts and re.fullmatch(r'-[A-Za-z]+',t):
   c=t[1:]
   if quiet: c=re.sub(r'[qlL]','',c)
   if c: keep.append('-'+c)
   i+=1; continue
  keep.append(t); i+=1
 out='grep '+' '.join(keep)
 if quiet:
  if not redirect: out+=' >/dev/null'
 elif mval is not None:
  out+=" | awk -v n=%s 'NR<=n'"%mval
 return out
def transform(s):
 for a,b in reversed(grep_spans(s)):
  seg=s[a:b]
  if re.search(r'(?:^|\s)(?:-[A-Za-z]*q[A-Za-z]*|--quiet|--silent|-m\s*\d+|--max-count)(?:\s|=|$)',seg): s=s[:a]+rewrite_grep(seg)+' '+s[b:]
 R=r'(?<=\|)(\s*)'
 s=re.sub(R+r'head\s+-n\s+("?\$[A-Za-z_]\w*"?|\d+)(?=\s|\||;|\)|$)',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head\s+-n(\d+)\b',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head\s+-(\d+)\b',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head(?=\s*(?:\||;|\)|$))',r"\1awk 'NR<=10'",s)
 s=re.sub(R+r"awk\s+'([^']*\bexit\b[^']*)'",lambda m:m.group(1)+"awk '_done { next } "+m.group(2).replace('exit','_done = 1; next')+"'",s)
 return s
def valid(old,new):
 # D4 の規則（transform）で 1 対 1 に写した形と、空白を除いて一字一句同じときだけ。
 return old!=new and norm(transform(old))==norm(new)
def pairs(diff):
 out=[]; path=None; old=[]; new=[]; start=[0]
 def flush():
  if old or new: out.append((path,old[:],new[:],start[0])); old.clear(); new.clear()
 for l in diff.splitlines():
  if l.startswith('diff --git '): flush(); path=l.split(' b/',1)[-1]
  elif l.startswith('@@'):
   flush(); m=re.search(r'\+(\d+)(?:,(\d+))?',l); start[0]=int(m.group(1))+(1 if m.group(2)=='0' else 0)
  elif l.startswith('-') and not l.startswith('---'): old.append(l[1:])
  elif l.startswith('+') and not l.startswith('+++'): new.append(l[1:])
 flush(); return out
def self_test_range(text):
 a=text.splitlines(); lo=hi=None
 for i,l in enumerate(a,1):
  if lo is None and re.match(r'self_test\(\)\s*\{',l):
   lo=i
   if l.rstrip().endswith('}'): hi=i; break
  elif lo is not None and l=='}': hi=i; break
 return lo,hi
def install_def(path,old,new):
 # (a) 照合の関数の定義（見出しから閉じ括弧まで）
 body=[x for x in new if x.strip()]
 return path=='tools/release/install-check.sh' and not old and bool(body) and body[0].startswith('scenario_name_exists()') and body[-1]=='}'
def install_pair(path,o,n):
 # (c) 元の 1874 行を関数の呼び出しに替えた 1 行（と、足した行へ移した `local script="$0"` の宣言）
 if path!='tools/release/install-check.sh': return False
 if 'list_scenarios | grep -Fxq -- "$name" ||' in o and o.replace('grep -Fxq -- "$name"','scenario_name_exists "$name"')==n: return True
 return 'local script="$0"' in o and o.replace(' script="$0"','',1)==n
def in_self_test(path,cur,start,count):
 # (b) self_test() の中だけ
 if path!='tools/release/install-check.sh': return False
 lo,hi=self_test_range(cur)
 return lo is not None and hi is not None and lo<=start and start+max(count,1)-1<=hi
def check(base,root):
 diff=subprocess.check_output(['git','diff','--unified=0',base,'--','tools'],cwd=root,text=True); bad=[]
 for path,old,new,start in pairs(diff):
  cur=(root/path).read_text(errors='replace') if (root/path).exists() else ''; remain=list(new)
  try: before=subprocess.check_output(['git','show',f'{base}:{path}'],cwd=root,text=True,stderr=subprocess.DEVNULL)
  except subprocess.CalledProcessError: before=''
  for o in old:
   if any(target(statement) and re.search(r'(^|\|\s*)(?:tail\s+-f|logcat(?!\s+-d)|yes\b|(?:cat|dd)\s+[^\n|]*(?:/dev/(?:u?random|zero)))',statement) for _,statement in joined(before) if o in statement):
    bad.append(f'{path}: -{o}')
  if install_def(path,old,new): continue
  inside=in_self_test(path,cur,start,len(new))
  for o in old:
   hit=[i for i,n in enumerate(remain) if valid(o,n) or (inside and install_pair(path,o,n))]
   if not hit: bad.append(f'{path}: -{o}')
   else: remain.pop(hit[0])
  for n in remain:
   if not inside: bad.append(f'{path}: +{n}')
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
  case('diff-ok',diff('set -o pipefail\nprintf x | grep -Fxq x\nprintf x | grep -m1 -q x\n','set -o pipefail\nprintf x | grep -Fx x >/dev/null\nprintf x | grep x >/dev/null\n',0)); case('diff-bad',diff('set -o pipefail\nprintf x | grep -Fxq x\n','set -o pipefail\nprintf y | grep -Fx x >/dev/null\n',1)); case('diff-bad-process-substitution',diff('set -o pipefail\nprintf x | grep -q x\n','set -o pipefail\ngrep -q x < <(printf x)\n',1)); case('diff-install-check',diff('set -euo pipefail\nself_test() {\n  local script="$0" body\n  list_scenarios | grep -Fxq -- "$name" || die x\n}\n','set -euo pipefail\nscenario_name_exists() {\n  grep -Fx -- "$1" >/dev/null\n}\n\nself_test() {\n  local body\n  echo added\n  list_scenarios | scenario_name_exists "$name" || die x\n}\n',0,'release/install-check.sh'))
  case('diff-install-check-bad',diff('set -euo pipefail\nself_test() { :; }\n','set -euo pipefail\nself_test() { :; }\necho outside\n',1,'release/install-check.sh'))
  case('diff-install-check-other-grep',diff('set -euo pipefail\nls | grep -Eq a || true\n','set -euo pipefail\nls | grep -Ei a >/dev/null || true\n',1,'release/install-check.sh'))
  case('diff-install-check-other-grep-ok',diff('set -euo pipefail\nls | grep -Eq a || true\n','set -euo pipefail\nls | grep -E a >/dev/null || true\n',0,'release/install-check.sh'))
  case('diff-install-check-call-outside',diff('set -euo pipefail\nlist_scenarios | grep -Fxq -- "$name" || die x\n','set -euo pipefail\nlist_scenarios | scenario_name_exists "$name" || die x\n',1,'release/install-check.sh'))
  case('diff-head-wrong-count',diff('set -o pipefail\nprintf x | head -n 2\n',"set -o pipefail\nprintf x | awk -v n=3 'NR<=n'\n",1))
  case('diff-head-ok',diff('set -o pipefail\nprintf x | head -n 2\n',"set -o pipefail\nprintf x | awk -v n=2 'NR<=n'\n",0))
  case('diff-grep-left-changed',diff('set -o pipefail\nprintf x | grep -Eq x\n','set -o pipefail\nprintf y | grep -E x >/dev/null\n',1))
  case('diff-grep-added-option',diff('set -o pipefail\nprintf x | grep -Eq x\n','set -o pipefail\nprintf x | grep -Ei x >/dev/null\n',1))
  case('diff-grep-no-devnull',diff('set -o pipefail\nprintf x | grep -Eq x\n','set -o pipefail\nprintf x | grep -E x\n',1))
  case('diff-grep-other-q-untouched',diff('set -o pipefail\ndocker ls -q | grep -qx a\n','set -o pipefail\ndocker ls | grep -x a >/dev/null\n',1))
  (d/'release').mkdir(); w('release/install-check.sh','set -euo pipefail\nprintf x | grep -q x\n'); case('root-install-check-scanned','release/install-check.sh:2:' in '\n'.join(scan(d.parent)))
  w('endless.sh','set -o pipefail\ntail -f x |\n grep -q x\n'); case('endless-left','endless.sh:2:' in '\n'.join(scan(d.parent))); case('diff-endless-left',diff('set -o pipefail\ntail -f x |\n grep -q x\n','set -o pipefail\ntail -f x |\n grep x >/dev/null\n',1,'endless.sh')); w('head.sh','set -o pipefail\nprintf x | head -1\nprintf x | head -n1\nprintf x | head -n "$count"\nprintf x | head\nprintf x | head -c 1\nprintf x | head -n -3\n'); w('grep-m.sh','set -o pipefail\nprintf x | grep -m1 x\n'); w('awk.sh',"set -o pipefail\nprintf x | awk '{print; exit}'\nprintf x | awk '{print}'\n"); o='\n'.join(scan(d.parent)); case('head',all(f'head.sh:{n}:' in o for n in range(2,6)) and 'head.sh:6:' not in o and 'head.sh:7:' not in o); case('grep-m','grep-m.sh:2:' in o); case('awk-exit','awk.sh:2:' in o and 'awk.sh:3:' not in o); case('diff-sibling-ok',diff('set -o pipefail\nprintf x | head -1\nprintf x | grep -m1 x\nprintf x | awk \'{print; exit}\'\n',"set -o pipefail\nprintf x | awk -v n=1 'NR<=n'\nprintf x | grep x | awk -v n=1 'NR<=n'\nprintf x | awk '_done { next } {print; _done = 1; next}'\n",0)); case('diff-sibling-bad',diff('set -o pipefail\nprintf x | head -1\n','set -o pipefail\nprintf x | sed -n 1p\n',1)); case('diff-sibling-bad-awk',diff("set -o pipefail\nprintf x | awk '{print; exit}'\n","set -o pipefail\nprintf x | awk '{print}'\n",1)); case('diff-combined',diff('set -o pipefail\nprintf x | grep -q x; printf y | head -1\n',"set -o pipefail\nprintf x | grep x >/dev/null; printf y | awk -v n=1 'NR<=n'\n",0)); case('diff-combined-drop',diff('set -o pipefail\nprintf x | grep -q x; printf y | head -1\n',"set -o pipefail\nprintf x | grep x >/dev/null\n",1))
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
