'''Draws the diagrams in public/. Run: python3 scripts/diagrams.py public'''
import sys
from html import escape
OUT=sys.argv[1]
C=dict(blue=('#e7f1fd','#2f6fb5'),green=('#e4f6ea','#2b8a4b'),red=('#fdeaea','#c23b3b'),yellow=('#fff6da','#a87b00'),gray=('#f1f3f5','#6b7280'),purple=('#f0eafd','#6b4fc0'))
INK='#1f2933'
class S:
    def __init__(s,w,h,title): s.w,s.h,s.t,s.b=w,h,title,[]
    def text(s,x,y,t,size=15,anchor='middle',color=INK,bold=False,mono=False):
        for i,l in enumerate(t.split('\n')):
            s.b.append(f'<text x="{x}" y="{y+i*(size+5)}" font-size="{size}" text-anchor="{anchor}" fill="{color}"'+(' font-weight="600"' if bold else '')+(' font-family="Menlo,Consolas,monospace"' if mono else '')+f'>{escape(l)}</text>')
    def box(s,x,y,w,h,t,c='gray',size=15,bold=False,dash=False):
        f,k=C[c]; s.b.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{f}" stroke="{k}" stroke-width="1.6"'+(' stroke-dasharray="6 5"' if dash else '')+'/>')
        n=len(t.split('\n')); s.text(x+w/2,y+h/2+size*.36-(n-1)*(size+5)/2,t,size,bold=bold)
    def line(s,pts,c=INK,dash=False,arrow=True,w=1.8):
        s.b.append(f'<polyline points="{" ".join(f"{a},{b}" for a,b in pts)}" fill="none" stroke="{c}" stroke-width="{w}"'+(' stroke-dasharray="6 5"' if dash else '')+(' marker-end="url(#a)"' if arrow else '')+'/>')
    def diamond(s,x,y,w,h,t):
        f,k=C['yellow']; s.b.append(f'<polygon points="{x},{y-h/2} {x+w/2},{y} {x},{y+h/2} {x-w/2},{y}" fill="{f}" stroke="{k}" stroke-width="1.6"/>')
        n=len(t.split('\n')); s.text(x,y+5-(n-1)*10,t)
    def save(s,name):
        open(f'{OUT}/{name}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {s.w} {s.h}" width="{s.w}" height="{s.h}" role="img" font-family="Inter,Helvetica,Arial,sans-serif"><title>{escape(s.t)}</title><defs><marker id="a" markerWidth="10" markerHeight="10" refX="8" refY="4" orient="auto"><path d="M0,0 L9,4 L0,8 z" fill="{INK}"/></marker></defs><rect width="{s.w}" height="{s.h}" rx="12" fill="#ffffff"/>'+'\n'.join(s.b)+'</svg>\n')

# 1. timeline
s=S(960,430,'The same crashing app, today and with a health check')
def bars(y,items):
    for x,w,t,c in items: s.box(x,y,w,44,t,c,14)
s.text(30,38,'Today',18,'start',bold=True)
s.text(30,78,'Deploy',14,'start'); s.text(30,142,'App',14,'start')
bars(50,[(110,90,'fetch','gray'),(205,150,'build','gray'),(360,110,'replace','yellow'),(475,150,'succeeded','green')])
bars(114,[(110,250,'old version answers','green'),(365,105,'no app','red'),(475,455,'new version crashes, restarts, crashes …','red')])
s.text(640,77,'← wrong: nobody checked the app',14,'start',C['red'][1])
s.line([(30,195),(930,195)],'#d5dae0',arrow=False)
s.text(30,232,'With the health check',18,'start',bold=True)
s.text(30,272,'Deploy',14,'start'); s.text(30,336,'App',14,'start')
bars(244,[(110,90,'fetch','gray'),(205,150,'build','gray'),(360,110,'replace','yellow'),(475,150,'check','blue'),(630,110,'failed','red')])
bars(308,[(110,250,'old version answers','green'),(365,105,'no app','red'),(475,150,'crashes','red'),(630,300,'stopped, and reported as failed','gray')])
s.text(755,271,'← right, with a reason',14,'start',C['green'][1])
s.text(480,395,'The first version makes the result honest. The app is still down until you deploy a working version.',14,color='#52606d')
s.save('health-check-timeline')

# 2. sequence
s=S(1000,800,'Who talks to whom during a health check')
L=dict(W=(90,'JobWorker'),D=(290,'Deployer'),H=(500,'HealthChecker'),K=(705,'Docker'),A=(905,'App container'))
for k,(x,n) in L.items():
    s.line([(x,60),(x,775)],'#b8c0c9',True,False,1.4); s.box(x-72,20,144,40,n,'purple' if k=='H' else 'blue',15,True)
def m(a,b,y,t,ret=False):
    x1,x2=L[a][0],L[b][0]; d=1 if x2>x1 else -1
    s.line([(x1,y),(x2-d*2,y)],dash=ret); s.text((x1+x2)/2,y-8,t,13)
m('W','D',100,'run(app, id, log)')
m('D','K',140,'remove old, docker run new'); m('K','D',175,'container started',True)
m('D','H',215,'wait_until_healthy(app)')
f,k=C['blue']; s.b.append(f'<rect x="412" y="240" width="575" height="250" rx="8" fill="{f}" fill-opacity=".35" stroke="{k}" stroke-dasharray="6 5"/>')
s.box(418,246,150,26,'loop, every 1 s','blue',13)
m('H','A',305,'GET /   (2 s limit)'); m('A','H',345,'refused, 5xx, or no answer',True)
m('H','K',395,'inspect: crashed?'); m('K','H',435,'running, 0 restarts',True)
s.text(700,474,'try again',13,color='#52606d')
s.b.append(f'<rect x="20" y="510" width="967" height="105" rx="8" fill="{C["green"][0]}" fill-opacity=".5" stroke="{C["green"][1]}"/>')
s.text(34,530,'Healthy',14,'start',C['green'][1],True)
m('A','H',545,'any status below 500',True); m('H','D',565,'Ok',True); m('D','W',595,'Release',True)
s.b.append(f'<rect x="20" y="630" width="967" height="140" rx="8" fill="{C["red"][0]}" fill-opacity=".5" stroke="{C["red"][1]}"/>')
s.text(34,650,'Crashed, or time ran out',14,'start',C['red'][1],True)
m('H','D',665,'HealthError',True); m('D','K',700,'logs, then stop'); m('D','W',745,'DeployFailure',True)
s.save('health-check-sequence')

# 3. loop
s=S(960,640,'The decision made on every attempt')
s.box(340,20,240,46,'Container started','gray'); s.line([(460,66),(460,98)])
s.box(340,100,240,54,'GET / with a 2 s limit','blue'); s.line([(460,154),(460,184)])
s.diamond(460,235,260,100,'Answered\nbelow 500?')
s.line([(590,235),(698,235)]); s.text(640,226,'yes',14)
s.box(700,205,220,60,'Healthy\ndeploy succeeded','green')
s.line([(460,285),(460,324)]); s.text(480,309,'no',14)
s.diamond(460,375,260,100,'Exited or\nrestarted?')
s.line([(590,375),(698,375)]); s.text(640,366,'yes',14)
s.box(700,345,220,60,'Failed now\n"the app crashed"','red')
s.line([(460,425),(460,464)]); s.text(480,449,'no',14)
s.diamond(460,515,260,100,'60 s passed?')
s.line([(590,515),(698,515)]); s.text(640,506,'yes',14)
s.box(700,480,220,70,'Failed\nwith the last problem seen','red')
s.line([(330,515),(150,515),(150,340)]); s.text(240,506,'no',14)
s.box(60,290,180,48,'Wait 1 s','gray'); s.line([(150,290),(150,127),(338,127)])
s.text(480,610,'A crash is noticed in a second or two. Only an app that hangs uses the whole 60 seconds.',14,color='#52606d')
s.save('health-check-loop')

# 4. address
s=S(960,560,'Where localhost points in each setup')
s.text(30,36,'cargo run: localhost is the machine Docker publishes ports on',16,'start',bold=True)
s.box(30,55,900,165,'','gray'); s.text(48,80,'Your computer',14,'start','#52606d')
s.box(70,110,210,70,'tharhosting\nprocess','blue'); s.box(400,110,180,70,'host port\n10000','yellow'); s.box(690,110,210,70,'app container\nport 80','green')
s.line([(280,145),(398,145)]); s.text(339,135,'127.0.0.1',13); s.line([(580,145),(688,145)])
s.text(30,265,'Docker Compose: localhost is tharhosting’s own container',16,'start',bold=True)
s.box(30,285,900,240,'','gray'); s.text(48,310,'Server',14,'start','#52606d')
s.box(60,330,270,175,'','blue',dash=True); s.text(195,352,'tharhosting container',13,color='#52606d')
s.box(90,365,210,50,'tharhosting process','blue'); s.box(90,445,210,44,'127.0.0.1:10000: nothing','red',14)
s.line([(195,415),(195,443)],C['red'][1])
s.box(470,355,180,70,'host port\n10000','yellow'); s.box(720,355,180,70,'app container\nport 80','green')
s.line([(300,390),(468,390)]); s.text(398,378,'host.docker.internal',12); s.line([(650,390),(718,390)])
s.save('health-check-address')

# 5. proxy
s=S(960,470,'Later: keeping the old version until the new one is healthy')
def stage(x,title,old,new,to,cap):
    s.text(x+140,36,title,16,bold=True); s.box(x+80,60,120,42,'visitors','gray'); s.line([(x+140,102),(x+140,133)])
    s.box(x+65,135,150,46,'proxy','purple',bold=True)
    s.box(x+5,270,125,70,*old); s.box(x+150,270,125,70,*new)
    for i,cx in enumerate((x+67,x+212)):
        if to==i: s.line([(x+140,181),(cx,268)],w=2.6)
    if cap[0]: s.line([(x+140,181),(x+212,268)],C['blue'][1],True); s.text(x+200,215,'check',13,'start',C['blue'][1])
    s.text(x+140,375,cap[1],14,color='#52606d')
stage(20,'1. Start next to it',('old\nport 10000','green'),('new\nport 10001','yellow'),0,(True,'Visitors still get\nthe old version.'))
stage(340,'2. Healthy: switch',('old\nport 10000','gray'),('new\nport 10001','green'),1,(False,'The proxy sends visitors\nto the new version.'))
stage(660,'3. Clean up',('old: removed','gray'),('new\nport 10001','green'),1,(False,'If step 1 fails, the new one is\nremoved. Nobody notices.'))
s.text(480,445,'This is what an AWS load balancer does during a blue/green deploy.',14,color='#52606d')
s.save('health-check-proxy')


# ---- Documentation pages ----
def seq(name,title,parts,steps,gap=205):
    """parts: names. steps: (from, to, text, is_reply) or ('band', text, color)."""
    h=100+sum(34 if t[0]=='band' else 38 for t in steps)
    w=gap*(len(parts)-1)+180; s=S(w,h,title); X=[90+i*gap for i in range(len(parts))]
    for x,n in zip(X,parts):
        s.line([(x,60),(x,h-15)],'#b8c0c9',True,False,1.4); s.box(x-78,20,156,40,n,'blue',14,True)
    y=95
    for t in steps:
        if t[0]=='band':
            f,k=C[t[2]]; s.b.append(f'<rect x="12" y="{y-14}" width="{w-24}" height="24" rx="6" fill="{f}"/>'); s.text(22,y+3,t[1],13,'start',k,True); y+=34; continue
        a,b,tx,r=t; x1,x2=X[a],X[b]; d=1 if x2>x1 else -1
        s.line([(x1,y+6),(x2-d*2,y+6)],dash=r); s.text((x1+x2)/2,y-2,tx,13); y+=38
    s.save(name)

s=S(960,170,'From a repository to a running app')
for i,(t,c) in enumerate([('git repository\nwith a Dockerfile','gray'),('checkout\non the server','gray'),('image\none per deploy','blue'),('container\nth-<app>','green'),('visitors\nhost port','purple')]):
    x=20+i*198; s.box(x,60,128,66,t,c,14)
    if i<4: s.line([(x+128,93),(x+196,93)]) if i<3 else s.line([(x+196,93),(x+130,93)])
    if i<4: s.text(x+162,60,['git\nclone','docker\nbuild','docker\nrun','HTTP'][i],13,color='#52606d')
s.save('overview')

s=S(1000,560,'The parts of tharhosting')
f,k=C['gray']; s.b.append(f'<rect x="185" y="30" width="600" height="410" rx="12" fill="{f}" stroke="{k}" stroke-dasharray="6 5"/>')
s.text(200,54,'one tharhosting process',14,'start','#52606d')
s.box(15,110,130,54,'you\nHTTP API','purple',14); s.box(15,200,130,54,'GitHub\npush webhook','purple',14)
s.text(215,108,'Accepts work',15,'start',bold=True); s.text(215,278,'Does the work',15,'start',bold=True)
for x,y,t,c in [(215,125,'api','blue'),(400,125,'services','blue'),(610,125,'db','yellow'),(610,295,'worker','green'),(400,295,'deployer','green'),(215,295,'tools','green')]: s.box(x,y,140,70,t,c,16,True)
s.box(840,125,145,70,'SQLite\napps, deployments,\njobs','yellow',13); s.box(840,295,145,70,'data folder\ncheckouts, logs','yellow',13)
s.box(215,480,140,56,'git, GitHub\nand Docker','purple',14)
s.line([(145,137),(213,150)]); s.line([(145,227),(213,180)]); s.line([(355,160),(398,160)]); s.line([(540,160),(608,160)]); s.line([(750,160),(838,160)])
s.line([(680,295),(680,197)]); s.text(690,250,'claims jobs,\nsaves results',13,'start')
s.line([(610,330),(542,330)]); s.line([(400,330),(357,330)]); s.line([(285,365),(285,478)]); s.line([(750,330),(838,330)])
s.save('architecture')

seq('deploy-sequence','A deploy from request to result',['client','API','SQLite','worker','git, Docker'],[
 (0,1,'POST /deploy',False),(1,2,'save deployment + job',False),(1,0,'202, status queued',True),
 ('band','Later, in the background','gray'),
 (3,2,'claim the oldest job',False),(3,2,'mark running, building',False),(3,4,'clone, build, run',False),(4,3,'done, or why not',True),(3,2,'save the result',False),
 ('band','Whenever the client asks','gray'),
 (0,1,'GET /deployments/<id>',False),(1,2,'read',False),(1,0,'succeeded or failed',True)])

s=S(960,330,'One operation per app')
s.box(370,40,220,240,'','yellow'); s.text(480,68,'AppOperationCoordinator',15,bold=True)
s.box(395,95,170,64,'app A\ntaken by the worker','red',14); s.box(395,190,170,64,'app B\nfree','green',14)
for y,t,r,c,ty in [(50,'worker\ndeploy A','goes ahead','green',110),(130,'API\nstop A','409, try later','red',142),(210,'API\nstop B','goes ahead','green',222)]:
    s.box(30,y,170,60,t,'blue',14); s.line([(200,y+30),(393,ty)]); s.line([(590,y+30),(728,y+30)]); s.box(730,y,200,60,r,c,14)
s.text(480,312,'The worker waits if the app is busy. The API answers right away.',14,color='#52606d')
s.save('permits')

s=S(960,730,'What the worker does, forever')
def col(y,h,t,c='gray'): s.box(330,y,260,h,t,c)
col(20,50,'Claim the oldest queued job','blue'); s.line([(460,70),(460,98)]); s.diamond(460,145,230,90,'Found one?')
s.line([(345,145),(170,145),(170,112)]); s.text(260,136,'no',14); s.box(90,62,160,48,'Wait 1 s'); s.line([(170,62),(170,40),(328,40)])
s.line([(460,190),(460,223)]); s.text(480,212,'yes',14)
col(225,54,"Wait for the app's permit",'yellow'); s.line([(460,279),(460,308)])
col(310,60,'Mark the job running\nand the deployment building'); s.line([(460,370),(460,398)])
col(400,54,'Run the Deployer','green'); s.line([(460,454),(460,483)])
col(485,60,'Save job, deployment and app\nin one transaction'); s.line([(460,545),(460,573)])
col(575,54,'Release the permit','yellow'); s.line([(590,602),(780,602),(780,40),(592,40)])
s.text(795,320,'next job',14,'start')
s.text(460,680,'A database error at any point: log it, wait 5 s, carry on.\nA failed deploy is a normal result, not an error.',14,color='#52606d')
s.save('worker-loop')

s=S(960,330,'What a failure means at each step')
s.text(20,36,'Step',14,'start','#52606d'); s.text(20,128,'Old app',14,'start','#52606d'); s.text(20,218,'If it fails',14,'start','#52606d')
for i,t in enumerate(['1. prepare','2. fetch','3. check','4. build','5. replace']):
    x=110+i*168; s.box(x,20 if 0 else 14,150,50,t,'yellow' if i==4 else 'blue',15,True)
    if i<4: s.line([(x+150,39),(x+166,39)],w=1.5)
s.box(110,98,654,50,'still there, untouched','green'); s.box(782,98,150,50,'removed','red')
s.box(110,186,654,56,'the app goes back to running or stopped, as before','green'); s.box(782,186,150,56,'the app is failed','red')
s.line([(773,80),(773,262)],C['red'][1],True,False); s.text(480,296,'Replacing the container is the point of no return, so everything that can fail earlier is done earlier.',14,color='#52606d')
s.save('deploy-steps')

s=S(960,400,'The life of a job')
for x,t,c in [(40,'queued','gray'),(290,'claimed','yellow'),(540,'running','blue')]: s.box(x,150,140,56,t,c,16,True)
s.box(790,80,140,56,'finished','green',16,True); s.box(790,230,140,56,'failed','red',16,True)
s.line([(180,178),(288,178)]); s.text(234,168,'worker takes it',13); s.line([(430,178),(538,178)]); s.text(484,168,'app is free',13)
s.line([(680,165),(788,112)]); s.text(728,122,'worked',13,'end'); s.line([(680,192),(788,252)]); s.text(726,240,'did not work',13,'end')
s.line([(360,150),(360,60),(110,60),(110,148)],dash=True); s.line([(610,150),(610,60),(360,60)],dash=True,arrow=False)
s.text(360,46,'server restarted, and fewer than 3 tries so far',13)
s.line([(360,206),(360,340),(860,340),(860,288)],dash=True); s.line([(610,206),(610,340)],dash=True,arrow=False); s.text(600,364,'server restarted, and 3 tries used',13)
s.save('job-states')

s=S(960,310,'Two deploys of the same app')
for y,t in [(52,'Deploy 1'),(122,'Deploy 2'),(222,'App status')]: s.text(20,y,t,14,'start')
def row(y,items):
    for x,w,t,c in items: s.box(x,y,w,44,t,c,14)
row(25,[(120,110,'queued','gray'),(235,230,'building','blue'),(470,130,'succeeded','green')])
row(95,[(180,285,'queued: go back to "deploying"?','gray'),(470,140,'"running"','yellow'),(615,150,'building','blue'),(770,160,'build failed','red')])
row(195,[(120,645,'deploying','blue'),(770,160,'running','green')])
s.line([(500,69),(500,93)]); s.text(622,84,'tells it how the app was left',13,'start','#52606d')
s.text(480,285,'Deploy 2 failed before touching the container, so the version from deploy 1 is still running.',14,color='#52606d')
s.save('queued-deploys')

s=S(960,350,'How the tables connect')
def table(x,n,cols,c):
    f,k=C[c]; h=52+len(cols)*24; s.b.append(f'<rect x="{x}" y="40" width="230" height="{h}" rx="8" fill="#fff" stroke="{k}" stroke-width="1.6"/><rect x="{x}" y="40" width="230" height="36" rx="8" fill="{f}" stroke="{k}" stroke-width="1.6"/>')
    s.text(x+115,64,n,16,bold=True)
    for i,l in enumerate(cols): s.text(x+14,100+i*24,l,13,'start',mono=True)
table(20,'apps',['id','name        unique','host_port   unique','env         JSON','status','current_deployment'],'blue')
table(365,'deployments',['id','app_id','status','trigger','commit, image','error'],'green')
table(710,'jobs',['seq         order','id','app_id','deployment_id unique','status, attempts','previous_status'],'yellow')
s.line([(365,120),(252,96)]); s.text(308,92,'many to 1',13); s.line([(710,168),(598,96)]); s.text(655,110,'1 to 1',13)
s.line([(250,216),(305,216),(305,280),(480,280),(480,238)],dash=True); s.text(395,300,'the last one that succeeded',13)
s.text(480,335,'Deleting an app deletes its deployments and jobs. jobs.app_id also points at apps.',13,color='#52606d')
s.save('tables')

s=S(960,320,'Why the deployment and its job are saved together')
s.text(30,36,'Two separate writes',16,'start',bold=True); s.text(30,186,'One transaction',16,'start',bold=True)
for x,w,t,c in [(30,190,'save deployment','green'),(260,120,'crash','red'),(420,150,'job never saved','gray'),(610,320,'stays queued: nothing will run it','red')]: s.box(x,55,w,52,t,c,14)
for x,w,t,c in [(30,190,'save deployment','yellow'),(260,120,'crash','red'),(420,150,'no commit','gray'),(610,320,'nothing was saved: send it again','green')]: s.box(x,205,w,52,t,c,14)
for y in (81,231):
    for a,b in [(220,258),(380,418),(570,608)]: s.line([(a,y),(b,y)])
s.text(480,298,'With the transaction, the database has both rows or neither.',14,color='#52606d')
s.save('transaction')

s=S(960,260,'The way of a request')
for i,(t,c,e) in enumerate([('log\nthe request','gray',''),('check\nthe token','yellow','401'),('handler\nreads the JSON','blue','400, 422'),('service\ndecides','blue','400, 404, 409'),('repository\nruns the SQL','green','409, 500')]):
    x=25+i*188; s.box(x,40,150,66,t,c,14)
    if i<4: s.line([(x+150,73),(x+186,73)])
    if e: s.line([(x+75,106),(x+75,150)],C['red'][1],True); s.box(x+10,152,130,42,e,'red',14)
s.text(480,232,'Each check stops the request as early as it can. Later steps never see a request that failed before them.',14,color='#52606d')
s.save('request-path')

s=S(960,690,'What happens to a webhook')
R=[('Signature\ncorrect?','no','401','red'),('Push to\na branch?','no','200, ignored','gray'),('Does an app use this\nrepo and branch?','no','200, nothing deployed','gray'),('Is the app busy?','yes','200, listed in skipped','yellow')]
s.box(330,15,260,42,'POST /webhooks/github','blue')
y=57
for q,a,o,c in R:
    s.line([(460,y),(460,y+28)]); s.diamond(460,y+80,300,104,q); s.line([(610,y+80),(688,y+80)]); s.text(648,y+71,a,14); s.box(690,y+54,240,52,o,c)
    y+=132; s.text(480,y+16,'no' if a=='yes' else 'yes',14)
s.line([(460,y),(460,y+28)]); s.box(330,y+30,260,48,'200, deploy queued','green')
s.save('webhook-flow')

seq('github-login','How a private repository is cloned',['Deployer','GitClient','GithubApp','GitHub'],[
 (0,1,'fetch(repo, branch)',False),(1,2,'token for this repo?',False),
 (2,3,'installed on it? (signed)',False),(3,2,'yes, installation 42',True),
 (2,3,'a token, please (signed)',False),(3,2,'token, valid for 1 hour',True),
 (2,1,'token (kept for next time)',True),(1,3,'git clone, with the token',False),(1,0,'commit SHA',True)],260)

s=S(960,250,'From a visitor to the app')
f,k=C['gray']; s.b.append(f'<rect x="235" y="25" width="700" height="165" rx="12" fill="{f}" stroke="{k}"/>'); s.text(250,48,'your server',13,'start','#52606d')
f,k=C['green']; s.b.append(f'<rect x="570" y="55" width="345" height="115" rx="10" fill="{f}" stroke="{k}"/>'); s.text(585,76,'container th-hello',13,'start','#52606d')
s.box(20,85,140,60,'visitor','purple'); s.box(265,85,200,60,'host_port 10000\non APP_BIND','yellow',14); s.box(595,88,130,60,'container_port\n80','blue',14); s.box(775,88,120,60,'your app\n0.0.0.0:80','blue',14)
s.line([(160,115),(263,115)]); s.line([(465,115),(593,118)]); s.text(520,104,'Docker',13); s.line([(725,118),(773,118)])
s.text(480,226,'tharhosting picks host_port and never changes it. container_port has to match what your app listens on.',14,color='#52606d')
s.save('ports')

s=S(960,410,'The life of an app')
for x,y,t,c in [(30,160,'created','gray'),(300,160,'deploying','blue'),(620,50,'running','green'),(620,270,'failed','red'),(800,160,'stopped','yellow')]: s.box(x,y,130,54,t,c,16,True)
s.line([(160,187),(298,187)]); s.text(229,177,'deploy',13)
s.line([(430,172),(618,88)]); s.text(505,112,'worked',13,'end'); s.line([(430,202),(618,286)]); s.text(505,270,'did not work',13,'end')
s.line([(750,77),(865,77),(865,158)]); s.text(812,68,'stop',13); s.line([(835,160),(835,120),(710,120),(710,106)]); s.text(765,138,'start',13)
s.line([(685,270),(685,106)]); s.text(677,195,'start, if it was\never deployed',13,'end')
s.line([(660,50),(660,22),(345,22),(345,158)],dash=True); s.text(500,15,'deploy again',13)
s.line([(660,324),(660,365),(345,365),(345,216)],dash=True); s.line([(865,214),(865,365),(660,365)],dash=True,arrow=False); s.text(500,384,'deploy again',13)
s.save('app-states')

seq('log-follow','Following a log while the app builds',['client','API','log file'],[
 (0,1,'GET /logs?offset=0',False),(1,2,'read from 0',False),(1,0,'text, X-Log-Offset: 2048, done: false',True),
 (0,1,'GET /logs?offset=2048',False),(1,2,'read from 2048',False),(1,0,'new text, X-Log-Offset: 3100, done: true',True)],330)

s=S(980,330,'How jobs move through the queue')
s.box(15,75,130,50,'you\nPOST /deploy','purple',14); s.box(15,155,130,50,'GitHub\npush','purple',14)
f,k=C['gray']; s.b.append(f'<rect x="200" y="35" width="400" height="215" rx="12" fill="{f}" stroke="{k}"/>'); s.text(215,58,'jobs table, ordered by seq',14,'start','#52606d')
for i,(q,a,st,c) in enumerate([(15,'blog','queued','gray'),(14,'hello','queued','gray'),(13,'shop','running, attempt 1','blue'),(12,'hello','finished','green')]):
    s.box(215,70+i*43,370,36,f'{q}     {a}     {st}',c,14)
s.line([(145,95),(213,95)]); s.line([(145,180),(175,180),(175,95)],arrow=False)
s.box(700,145,130,70,'worker\none at a time','green',14); s.line([(587,174),(698,174)]); s.text(643,164,'claims',13)
s.box(865,145,100,70,'Docker','purple',14); s.line([(830,180),(863,180)])
s.text(765,250,'Next: 14, the oldest\nthat is still queued',13,color='#52606d')
s.text(490,300,'Rows are never moved or removed when a job ends. Only the status changes, so the queue is also the history.',14,color='#52606d')
s.save('job-queue')

s=S(980,300,'One deploy, seen in three places')
E=[130,290,430,700,960]
for i,t in enumerate(['request','worker takes it','app is free','result saved']): s.line([(E[i],38),(E[i],232)],'#b8c0c9',True,False,1.2); s.text(E[i]+4,30,t,13,'start','#52606d')
for y,n,items in [(50,'job',[(0,1,'queued','gray'),(1,2,'claimed','yellow'),(2,3,'running','blue'),(3,4,'finished','green')]),(115,'deployment',[(0,2,'queued','gray'),(2,3,'building','blue'),(3,4,'succeeded','green')]),(180,'app',[(0,3,'deploying','blue'),(3,4,'running','green')])]:
    s.text(20,y+27,n,15,'start',bold=True)
    for a,b,t,c in items: s.box(E[a]+3,y,E[b]-E[a]-6,44,t,c,14)
s.text(490,272,'All three change together at the end, in one transaction.',14,color='#52606d')
s.save('job-timeline')

s=S(980,330,'One busy app holds up the others')
s.text(20,34,'Today: one worker',16,'start',bold=True); s.text(20,190,'With a second worker',16,'start',bold=True)
def row(y,n,items):
    s.text(20,y+27,n,14,'start')
    for x,w,t,c in items: s.box(x,y,w,42,t,c,14)
row(50,'hello',[(120,360,'being stopped or deleted','yellow'),(485,220,'deploying','blue')])
row(100,'blog',[(120,585,'waits, although it is free','red'),(710,250,'deploying','blue')])
row(205,'hello',[(120,360,'being stopped or deleted','yellow'),(485,220,'worker 1: deploying','blue')])
row(255,'blog',[(120,250,'worker 2: deploying','blue'),(375,150,'done','green')])
s.save('queue-blocking')

s=S(980,330,'Who uses the data folder')
f,k=C['gray']; s.b.append(f'<rect x="360" y="20" width="260" height="270" rx="12" fill="{f}" stroke="{k}"/>'); s.text(375,44,'.tharhosting/',14,'start','#52606d')
for y,t in [(58,'tharhosting.db'),(138,'checkouts/<app id>/'),(218,'logs/<deployment id>.log')]: s.box(380,y,220,54,t,'yellow',14)
for y,a,b in [(58,'API and worker\nsave','API and worker\nread'),(138,'git\nclones into it','docker build\nreads it'),(218,'worker and Docker\nadd lines','API\nreads from an offset')]:
    s.box(60,y,190,54,a,'blue',14); s.box(730,y,190,54,b,'green',14); s.line([(250,y+27),(378,y+27)]); s.line([(600,y+27),(728,y+27)])
s.text(490,315,'Images and containers are not here. Docker keeps those itself.',14,color='#52606d')
s.save('data-folder')

s=S(980,300,'What happens to each migration at startup')
s.box(20,110,190,60,'a migration built\ninto the program','blue',14); s.line([(210,140),(258,140)])
s.diamond(370,140,220,100,'Already applied\nto this database?'); s.line([(480,140),(548,140)]); s.text(514,130,'yes',14)
s.diamond(660,140,220,100,'Same checksum\nas then?'); s.line([(770,140),(818,140)]); s.text(794,130,'yes',14)
s.box(820,112,145,56,'skip it','gray')
s.line([(370,190),(370,228)]); s.text(388,214,'no',14); s.box(280,230,180,50,'run it, remember it','green',14)
s.line([(660,190),(660,228)]); s.text(678,214,'no',14); s.box(555,230,210,50,'the server does not start','red',14)
s.save('migrations')

# ---- Plans: rollback, cleanup, limits, secrets ----
s=S(980,290,'A deploy and a rollback')
def steps(y,n,items):
    s.text(20,y+30,n,15,'start',bold=True)
    for i,(t,c) in enumerate(items):
        x=130+i*140; s.box(x,y,122,50,t,c,14,dash=(t=='skipped'))
        if i<len(items)-1: s.line([(x+122,y+25),(x+138,y+25)],w=1.5)
steps(30,'Deploy',[('queue','gray'),('fetch','blue'),('check','blue'),('build','blue'),('replace','yellow'),('save result','green')])
steps(140,'Rollback',[('queue','gray'),('find image','purple'),('skipped','gray'),('skipped','gray'),('replace','yellow'),('save result','green')])
s.text(490,240,'A rollback is a deploy that starts from an image that already exists.\nIt takes seconds, and it cannot fail because of the code, the network or the build.',14,color='#52606d')
s.save('rollback-steps')

s=S(980,330,'Rolling back adds to the history')
for i,(t,c) in enumerate([('deployment 1\nsucceeded','green'),('deployment 2\nsucceeded, but broken','red'),('deployment 3\nrollback of 1','green')]):
    x=60+i*310; s.box(x,40,220,64,t,c,14)
    if i<2: s.line([(x+220,72),(x+308,72)])
s.box(60,185,220,60,'image hello:aaa','blue',14); s.box(370,185,220,60,'image hello:bbb','gray',14)
s.line([(170,104),(170,183)]); s.text(182,150,'built',13,'start'); s.line([(480,104),(480,183)]); s.text(492,150,'built',13,'start')
s.line([(790,104),(790,275),(170,275),(170,247)],C['green'][1],True); s.text(610,268,'uses it again',13)
s.text(490,310,'Deployment 1 is never changed. The history shows what really happened, in order.',14,color='#52606d')
s.save('rollback-history')

s=S(980,250,'Which images to keep, with N = 3')
s.text(20,34,'oldest',13,'start','#52606d'); s.text(960,34,'newest',13,'end','#52606d')
for i,(t,k,c) in enumerate([('aaa\nsucceeded','remove','red'),('bbb\nsucceeded','remove','red'),('ccc\nsucceeded','keep','green'),('ddd\nfailed to start','remove','red'),('eee\nsucceeded','keep','green'),('fff\nrunning now','keep','green')]):
    x=20+i*158; s.box(x,50,146,64,t,'blue' if k=='keep' else 'gray',14); s.line([(x+73,114),(x+73,140)]); s.box(x+18,142,110,38,k,c,14)
s.text(490,220,'Count images that worked, not deployments. A version that never started is nothing to go back to.',14,color='#52606d')
s.save('cleanup-keep')

s=S(980,340,'Images share layers')
for x,n,top in [(60,'image fff','your code (fff)'),(370,'image eee','your code (eee)')]:
    s.text(x+120,34,n,15,bold=True); s.box(x,50,240,48,top,'yellow',14)
s.box(60,110,550,48,'installed packages: stored once','blue',14); s.box(60,170,550,48,'node:22-alpine: stored once','blue',14)
s.box(690,50,250,48,'removing eee frees only this','green',14); s.line([(688,74),(612,74)],dash=True)
s.box(690,110,250,108,'still needed by fff,\nso it stays','gray',14); s.line([(688,164),(612,164)],dash=True)
s.box(60,255,880,44,'build cache: kept by Docker separately, and not removed with the images','red',14)
s.save('cleanup-layers')

s=S(980,330,'One server with 4 GB of memory')
s.text(20,34,'No limits',16,'start',bold=True); s.text(20,184,'512 MB per app',16,'start',bold=True)
for x,w,t,c in [(20,90,'shop','green'),(115,680,'blog leaks memory and keeps growing','red'),(800,160,'no room left','gray')]: s.box(x,50,w,50,t,c,14)
s.text(20,128,'The system starts killing processes. It may pick shop, or tharhosting itself.',14,'start','#52606d')
for x,w,t,c in [(20,90,'shop','green'),(115,130,'blog: at limit','red'),(250,710,'free','gray')]: s.box(x,200,w,50,t,c,14)
s.text(20,278,'Only blog is killed and restarted. Everyone else is unaffected.',14,'start','#52606d')
s.save('limits-host')

s=S(980,290,'What happens at the limit')
for y,a,b,c,d,col in [(40,'memory\nuses more than allowed','cannot be taken back','the app is killed\nexit code 137','Docker restarts it','red'),(150,'CPU\nwants more than allowed','can be shared out in time','the app gets slower','nothing crashes','yellow')]:
    s.box(20,y,220,64,a,'blue',14); s.line([(240,y+32),(268,y+32)]); s.box(270,y,220,64,b,'gray',14); s.line([(490,y+32),(518,y+32)]); s.box(520,y,220,64,c,col,14); s.line([(740,y+32),(768,y+32)]); s.box(770,y,190,64,d,'gray',14)
s.text(490,262,'So a memory limit that is too low breaks an app, while a CPU limit that is too low only slows it down.',14,color='#52606d')
s.save('limits-exceeded')

s=S(980,360,'Where a secret value can be read')
s.box(20,140,150,64,'you\nset DB_PASSWORD','purple',14); s.line([(170,172),(228,172)]); s.box(230,140,140,64,'tharhosting','blue',15,True)
for y,t,n,c in [(20,'tharhosting.db and backups','encryption fixes this','green'),(100,'GET /api/apps','hide the values in answers','yellow'),(180,'docker inspect on the server','not fixed','red'),(260,'inside the app itself','has to be readable there','gray')]:
    s.box(470,y,230,56,t,'yellow' if 0 else 'blue',14); s.line([(370,172),(420,172),(420,y+28),(468,y+28)]); s.box(740,y,225,56,n,c,14); s.line([(700,y+28),(738,y+28)])
s.text(490,344,'Encryption at rest protects a stolen file. It does not protect a server someone has already broken into.',14,color='#52606d')
s.save('secrets-exposure')

s=S(980,370,'Envelope encryption')
f,k=C['yellow']; s.b.append(f'<rect x="360" y="30" width="600" height="270" rx="12" fill="{f}" fill-opacity=".5" stroke="{k}"/>'); s.text(376,54,'tharhosting.db',14,'start','#52606d')
s.box(20,85,240,64,'master key\nTHARHOSTING_SECRET_KEY','purple',14)
for y,a in [(80,'shop'),(190,'blog')]:
    s.box(390,y,230,72,f'data key of {a}\nlocked with the master key','blue',14); s.box(710,y,230,72,f'env of {a}\nlocked with its data key','green',14); s.line([(620,y+36),(708,y+36)]); s.text(664,y+27,'unlocks',13)
s.line([(260,117),(388,117)]); s.text(312,108,'unlocks',13); s.line([(300,117),(300,226),(388,226)])
s.text(140,175,'never in the database',13,color='#52606d')
s.text(490,340,'To change the master key, lock the small data keys again. The values themselves are not touched.',14,color='#52606d')
s.save('secrets-envelope')
