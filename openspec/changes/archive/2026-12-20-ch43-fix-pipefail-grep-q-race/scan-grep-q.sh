#!/usr/bin/env bash
# 使い方: --root DIR | --check-diff BASE | --self-tests BASE | --self-test
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
exec python3 - "$@" "$ROOT" <<'PY'
import re, subprocess, sys, tempfile
from pathlib import Path
args=sys.argv[1:]; root_arg=Path(sys.argv[-1]).resolve(); args=args[:-1]
EXCLUSIONS={
# ヒアドキュメントの中身（シェルのパイプとして走らない）は除外の一覧ではなく scan() が読み飛ばす。
# ただし中身が自分で pipefail を立てる偽のスクリプトなら、パイプとして走るので見る（review/code.md R1 (d)）。
 'tools/release/check-guards.sh': [(re.compile(r'\bhas\) sed .*grep -qE'), '偽の ci.yml の置換文')],
 'tools/release/check-ng-observations.sh': [(re.compile(r'^rc1=0; sc\.exe query \| grep -q "\^FIRSTLINE\$" \|\| rc1=\$\?$'), '読み手が先に閉じる形をわざと踏む自己試験の、単引用符の文字列（run_case に渡す）')],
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
def joined(s,skip=()):
 # 行末の | と \ でつないで 1 つの文にする。skip の行（ヒアドキュメントの中身）にはつながない。
 a=s.splitlines() if isinstance(s,str) else s; out=[]; i=0
 while i<len(a):
  if i+1 in skip: i+=1; continue
  n=i+1; v=a[i]
  while i+1<len(a) and (i+2) not in skip and (re.search(r'(?:\|\|?|&&)\s*(?:#.*)?$',v) or re.search(r'\\\s*(?:#.*)?$',v)):
   # 行末の || と && も次の行に続く（|| を | と読んで | | にしない）
   v=re.sub(r'(\|\|?|&&)\s*(?:#.*)?$',r' \1 ',v); v=re.sub(r'\\\s*(?:#.*)?$',' ',v); i+=1; v+=a[i].strip()
  out.append((n,v)); i+=1
 return out
def heredoc_opens(line):
 # 引用符の外の << だけを開きとみなし（<<< と $(( … )) の << は除く）、終わりの語を順に返す。
 out=[]; i=0; n=len(line); q=None; arith=0
 while i<n:
  c=line[i]
  if q=="'":
   if c=="'": q=None
   i+=1; continue
  if c=='\\': i+=2; continue
  if q=='"':
   if c=='"': q=None
   i+=1; continue
  if c in '\'"': q=c; i+=1; continue
  if c=='#' and (i==0 or line[i-1] in ' \t;&|('): break
  if line.startswith('$((',i): arith+=1; i+=3; continue
  if arith and line.startswith('))',i): arith-=1; i+=2; continue
  if not arith and line.startswith('<<',i) and not line.startswith('<<<',i):
   m=re.match(r'<<-?\s*([\'"]?)([A-Za-z_][A-Za-z0-9_]*)\1',line[i:])
   if m: out.append((m.group(2),line[i+2:i+3]=='-')); i+=m.end(); continue
  i+=1
 return out
def heredoc_bodies(a):
 # 生の行で、ヒアドキュメントの中身の行の番号（1 から）を、ヒアドキュメントごとに返す。
 bodies=[]; i=0
 while i<len(a):
  opens=heredoc_opens(a[i]); i+=1
  for word,dash in opens:
   body=[]
   while i<len(a) and (a[i].lstrip('\t') if dash else a[i])!=word: body.append(i+1); i+=1
   bodies.append(body); i+=1
 return bodies
def substitutions(s):
 # 単引用符の外の $( … ) の中身（二重引用符の中も含む）を返す。
 out=[]; i=0; n=len(s); q=None
 while i<n:
  c=s[i]
  if q=="'":
   if c=="'": q=None
   i+=1; continue
  if c=='\\': i+=2; continue
  if c=="'" and q is None: q="'"; i+=1; continue
  if c=='"': q=None if q=='"' else '"'; i+=1; continue
  if s.startswith('$(',i) and not s.startswith('$((',i):
   j=i+2; depth=1; qq=None
   while j<n and depth:
    d=s[j]
    if qq=="'":
     if d=="'": qq=None
    elif d=='\\': j+=1
    elif qq=='"':
     if d=='"': qq=None
     elif s.startswith('$(',j): depth+=1; j+=1
    elif d in '\'"': qq=d
    elif d=='(': depth+=1
    elif d==')': depth-=1
    j+=1
   out.append(s[i+2:j-1] if not depth else s[i+2:j]); i=j; continue
  i+=1
 return out
def awk_programs(r):
 # パイプの右の awk の引数を字句に分け、オプション（-F・-v・-f とその値）の後の最初の引数をプログラムとして返す。
 out=[]
 for m in re.finditer(r'(?:^|\s)awk(?=\s)',r):
  toks=TOK.findall(r[m.end():]); i=0
  while i<len(toks):
   t=toks[i]
   if t in ('-F','-v','-f'): i+=2; continue
   if re.match(r'-[Fv].|--',t): i+=1; continue
   if t.startswith("'") and t.endswith("'"): out.append(t[1:-1])
   elif t.startswith('"') and t.endswith('"'): out.append(t[1:-1])
   break
 return out
def excluded(rel,line):
 if line.lstrip().startswith('#'): return True
 if any(p.search(line) for p,_ in EXCLUSIONS.get('*',[])+EXCLUSIONS.get(rel,[])): return True
 # sed の置換文だけを除外し、同じ行にある実行中の sed | grep は残す。
 return bool(re.search(r'\bsed\b.*s#.*grep',line) and not re.search(r'(?<!\|)\|(?!\|)',line))
def target(s):
 if any(target(x) for x in substitutions(s)): return True
 s=re.sub(r"'[^']*'|\"[^\"]*\"",lambda m:m.group(0).replace(';','\x01').replace('&','\x02').replace('|','\x03'),s)
 parts=[]
 # パイプの右に来るのは、| の直後から次の && || ; までの命令だけ（その後ろの命令はパイプの右ではない）
 for r0 in re.split(r'(?<!\|)\|(?!\|)',s)[1:]: parts.append(re.split(r'&&|\|\||;',r0)[0])
 for r in parts:
  rd=re.sub(r"'[^']*'|\"[^\"]*\"", " ", r)
  # -q は grep の何番目の引数でも拾う（review/code.md R11）。-- の後ろは引数でないので見ず、q を含む長い引数（--include=*.sql など）は拾わない
  if re.search(r'\bgrep\s+(?:(?!--(?:\s|$))[^\s]+\s+)*?(?:-[A-Za-z]*q[A-Za-z]*|--quiet|--silent)(?:\s|$)',rd) or re.search(r'\bgrep\s+(?:[^\s]+\s+)*?(?:-m\s*\d+|-m\d+|--max-count(?:=|\s+)\d+)(?:\s|$)',rd): return True
  if re.search(r'(?:^|\s)head(?:\s|$)',rd) and not re.search(r'(?:^|\s)head\s+(?:-[cC]|-n\s*-\d+|-n-\d+)',rd) and (re.search(r'\bhead\s*$',rd) or re.search(r'\bhead\s+(?:-\d+|-n\s*\d+|-n\s+"?\$)',r)): return True
  if re.search(r'(?:^|\s)awk(?:\s|$)',rd):
   programs=awk_programs(r)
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
  rel=str(p.relative_to(root)); a=p.read_text(errors='replace').splitlines()
  bodies=heredoc_bodies(a); skip={n for b in bodies for n in b}
  for n,line in joined(a,skip):
   if not excluded(rel,line) and target(line): out.append(f'{rel}:{n}: {line.strip()}')
  for b in bodies:
   # ヒアドキュメントで作る偽のスクリプトが自分で pipefail を立てるなら、その中身もパイプとして走る。
   if not b or not pipefail('\n'.join(a[k-1] for k in b)): continue
   sub=['']*len(a)
   for k in b: sub[k-1]=a[k-1]
   for n,line in joined(sub,set(range(1,len(a)+1))-set(b)):
    if not excluded(rel,line) and target(line): out.append(f'{rel}:{n}: {line.strip()}')
 return sorted(set(out),key=lambda x:(x.split(':')[0],int(x.split(':')[1])))
def norm(s): return re.sub(r'\s+','',s)
TOK=re.compile(r"""(?:'[^']*'|"(?:\\.|[^"\\])*"|\\.|[^\s'"|&;)\\])+""")
def grep_spans(s,cont=False):
 # 引用符の外にある grep の命令ごとに、その引数の終わり（| || && ; ) 行末）までの範囲を返す。
 out=[]; i=0; n=len(s); q=None
 while i<n:
  c=s[i]
  if q:
   if c=='\\' and q=='"': i+=2; continue
   if c==q: q=None
   i+=1; continue
  if c in '\'"': q=c; i+=1; continue
  # パイプの右の grep だけ（行頭の grep は、前の行が | で終わるとき cont=True で数える）。<<< やファイルを読む grep は変えない
  before=s[:i].rstrip(' \t')
  m=re.match(r'grep(?=\s|$)',s[i:]) if ((i==0 or s[i-1] in ' \t(;&|{!') and ((before=='' and cont) or (before.endswith('|') and not before.endswith('||')))) else None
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
def transform(s,cont=False):
 for a,b in reversed(grep_spans(s,cont)):
  seg=s[a:b]
  if re.search(r'(?:^|\s)(?:-[A-Za-z]*q[A-Za-z]*|--quiet|--silent|-m\s*\d+|--max-count)(?:\s|=|$)',seg): s=s[:a]+rewrite_grep(seg)+' '+s[b:]
 R=r'(?<=\|)(\s*)'
 s=re.sub(R+r'head\s+-n\s+("?\$[A-Za-z_]\w*"?|\d+)(?=\s|\||;|\)|$)',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head\s+-n(\d+)\b',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head\s+-(\d+)\b',r"\1awk -v n=\2 'NR<=n'",s); s=re.sub(R+r'head(?=\s*(?:\||;|\)|$))',r"\1awk 'NR<=10'",s)
 # awk のオプション（-F ':'・-v n=1・-f）はそのまま写し、その後のプログラムだけを書き換える（review/code.md R1 (b)）
 AWKOPT=r"(?:\s+(?:-[Fv]\s*(?:'[^']*'|\"[^\"]*\"|[^\s'\"]+)|-f\s*\S+))*"
 s=re.sub(R+r"awk("+AWKOPT+r")\s+'([^']*\bexit\b[^']*)'",lambda m:m.group(1)+"awk"+m.group(2)+" '_done { next } "+re.sub(r'\bexit\b','_done = 1; next',m.group(3))+"'",s)
 return s
def valid(old,new,cont=False):
 # D4 の規則（transform）で 1 対 1 に写した形と、空白を除いて一字一句同じときだけ。
 return old!=new and norm(transform(old,cont))==norm(new)
def continued(before,o):
 # base の木で、o の直前の行が | で終わる（o の行頭の命令がパイプの右）か
 a=before.splitlines()
 return any(a[k+1]==o and re.search(r'(?<!\|)\|\s*(?:#.*)?$',a[k]) for k in range(len(a)-1))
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
   hit=[i for i,n in enumerate(remain) if valid(o,n,continued(before,o)) or (inside and install_pair(path,o,n))]
   if not hit: bad.append(f'{path}: -{o}')
   else: remain.pop(hit[0])
  for n in remain:
   if not inside: bad.append(f'{path}: +{n}')
 if bad: print('\n'.join(bad))
 return 1 if bad else 0
def ci_self_tests(root):
 # .github/workflows/*.yml が `<パス> --self-test` の形で走らせる tools/ のスクリプト（design D5）
 out=set()
 for y in sorted((root/'.github'/'workflows').glob('*.yml')):
  for m in re.finditer(r'(?:\.\.?/)?(tools/[^\s;&|]+\.sh)\s+--self-test(?=\s|;|&|\||$)',y.read_text(errors='replace'),re.M): out.add(m.group(1))
 return out
def self_tests(base,root):
 # base から変わった tools/ のスクリプトのうち CI が --self-test で走らせるものを走らせ、落ちたものの名前と rc を stderr に出す（review/code.md R5）
 names=subprocess.check_output(['git','diff','--name-only',base,'--','tools'],cwd=root,text=True).splitlines(); ci=ci_self_tests(root); bad=[]
 for n in names:
  if n not in ci or not (root/n).exists(): continue
  print(f'== self-tests: {n} --self-test',file=sys.stderr,flush=True)
  rc=subprocess.run(['bash',str(root/n),'--self-test'],cwd=root).returncode
  if rc!=0: bad.append((n,rc)); print(f'NG: {n} --self-test rc={rc}',file=sys.stderr,flush=True)
 if bad: print('== self-tests: 通らなかった: '+', '.join(f'{n} (rc={rc})' for n,rc in bad),file=sys.stderr)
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
  # review/code.md R1: 洗い出しの盲点（(a) 引用符の中の $( … )・(b) awk -F ':'・(c1) 引用符の中の <<・(c2) 終わりの語の前の行が | で終わるヒアドキュメント・(d) pipefail を立てる偽のスクリプトの中身）
  w('quoted-sub.sh','set -euo pipefail\na="$(seq 1 9 | head -n 1)"\nb="$(printf x | grep -q x && echo y)"\n'); w('awk-opt.sh',"set -euo pipefail\nb() { seq 1 9 | awk -F ':' '{ print; exit }'; }\nc() { seq 1 9 | awk -F ':' '{ print }'; }\n")
  w('heredoc-quoted.sh','set -euo pipefail\nmkcopy \'cat <<-"EOF" >x\'\nsed -n \'/<<EOF/,/^EOF/p\' x\nprintf x | grep -q x\n'); w('heredoc-raw-end.sh',"set -euo pipefail\ncat <<'MD' >x\n| a | b |\nMD\nprintf x | grep -q x\n")
  w('heredoc-body.sh',"set -euo pipefail\ncat >adb <<'ADB'\n#!/bin/bash\nset -euo pipefail\nprintf x | grep -q x\nADB\ncat >py <<'PY2'\nprintf x | grep -q x\nPY2\n")
  w('after-and.sh','set -euo pipefail\nprintf x | wc -l && grep -q x f\nprintf x |\n grep -q x ||\n echo no\n')
  o='\n'.join(scan(d.parent))
  case('quoted-substitution','quoted-sub.sh:2:' in o and 'quoted-sub.sh:3:' in o); case('awk-option','awk-opt.sh:2:' in o and 'awk-opt.sh:3:' not in o)
  case('heredoc-in-quotes','heredoc-quoted.sh:4:' in o); case('heredoc-end-raw','heredoc-raw-end.sh:5:' in o and 'heredoc-raw-end.sh:3:' not in o)
  case('heredoc-pipefail-body','heredoc-body.sh:5:' in o and 'heredoc-body.sh:8:' not in o); case('after-and','after-and.sh:2:' not in o and 'after-and.sh:3:' in o and '| |' not in o)
  case('diff-awk-option',diff("set -o pipefail\nseq 9 | awk -F ':' '{ print; exit }'\n","set -o pipefail\nseq 9 | awk -F ':' '_done { next } { print; _done = 1; next }'\n",0))
  case('diff-quoted-substitution',diff('set -o pipefail\na="$(seq 9 | head -n 1)"\n',"set -o pipefail\na=\"$(seq 9 | awk -v n=1 'NR<=n')\"\n",0))
  case('diff-file-grep-untouched',diff('set -o pipefail\ngrep -q x f && \\\n  ! seq 9 | grep -q y \\\n  || echo no\n','set -o pipefail\ngrep x f >/dev/null && \\\n  ! seq 9 | grep y >/dev/null \\\n  || echo no\n',1))
  case('diff-continued-grep',diff('set -o pipefail\nseq 9 |\n  grep -Eq y ||\n  echo no\n','set -o pipefail\nseq 9 |\n  grep -E y >/dev/null ||\n  echo no\n',0))
  # review/code.md R11: 2 つ目以降の引数の -q も拾い、q を含む長い引数と -- の後ろの -q は拾わない
  w('q-later.sh','set -o pipefail\nprintf x | grep -F -q x\nprintf x | grep --include=*.sql x\nprintf x | grep -- -q\nprintf x | grep -F x\nprintf x | grep -e x --quiet\n'); o='\n'.join(scan(d.parent))
  case('q-later','q-later.sh:2:' in o and 'q-later.sh:3:' not in o and 'q-later.sh:4:' not in o and 'q-later.sh:5:' not in o and 'q-later.sh:6:' in o)
  # review/code.md R12: 0 行のときは何も出さない
  case('empty-listing',listing([])=='' and listing(['a.sh:1:x'])=='a.sh:1:x\n')
  # review/code.md R5: --self-tests は CI が走らせるものだけを走らせ、落ちたものの名前と rc を出す
  with tempfile.TemporaryDirectory() as gd:
   g=Path(gd); (g/'tools').mkdir(); (g/'.github'/'workflows').mkdir(parents=True); (g/'.github'/'workflows'/'ci.yml').write_text('      - run: ./tools/bad.sh --self-test\n')
   for n in ('bad.sh','other.sh'): (g/'tools'/n).write_text('[ "$1" = --self-test ] && exit 0\n')
   subprocess.run(['git','init','-q'],cwd=g,check=True); subprocess.run(['git','add','.'],cwd=g,check=True); subprocess.run(['git','-c','user.email=x@y','-c','user.name=x','commit','-qm','base'],cwd=g,check=True)
   b=subprocess.check_output(['git','rev-parse','HEAD'],cwd=g,text=True).strip()
   for n in ('bad.sh','other.sh'): (g/'tools'/n).write_text('[ "$1" = --self-test ] && exit 7\n')
   import io, contextlib
   err=io.StringIO()
   with contextlib.redirect_stderr(err): rc=self_tests(b,g)
   case('self-tests-names',rc==1 and 'NG: tools/bad.sh --self-test rc=7' in err.getvalue() and 'other.sh' not in err.getvalue())
def listing(h): return '\n'.join(h)+'\n' if h else ''
def main():
 if not args or args[0]=='--root': h=scan(Path(args[1]).resolve() if len(args)>1 else root_arg); sys.stdout.write(listing(h)); raise SystemExit(1 if h else 0)
 if args[0]=='--check-diff': raise SystemExit(check(args[1],root_arg))
 if args[0]=='--self-test': selftest(root_arg); return
 if args[0]=='--self-tests': raise SystemExit(self_tests(args[1],root_arg))
 raise SystemExit('使い方が不正です')
main()
PY
