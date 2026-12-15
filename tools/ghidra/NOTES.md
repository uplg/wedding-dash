# Wedding Dash.exe — Ghidra field/semantics notes (1:1 port)

Decompiled corpus: tools/ghidra/decompiled/ (seeds.txt = 667 vtable-method/ctor-ref
functions; closure*.txt = transitive callees <0x470000; 1941 functions total).
RTTI: tools/ghidra/rtti.json + classes.txt (164 classes with vftables).
Lua scripts: tools/ghidra/lua-raw/ (233 .lua from assets.pfp), lua-dis/ (97 disassemblies).

## TGameLevel (this) fields
- +0x40 TutorialMgr subobject (dispatcher FUN_0041fb80, matcher FUN_0041d930,
  step advance FUN_0041f890, update FUN_0041eb80(dt), step-advance FUN_0041e930,
  emit wrappers FUN_00420dc0(cond,code,obj)/FUN_00420f10)
- +0x968 state: 2=playing, 3=win-dialog, 4=lose-dialog, 5=celebration(10s,+1438 timer),
  6=level-loaded/intro-LevelDialog, 10=loading(ctor FUN_00458ed0 called by dispatcher),
  13=pause(saved state at +0xa4c; FUN_0044a450 toggles, loads pausemenu.lua),
  15=?, 17=selection-waiting (polls global selectionDone==1 -> FUN_00451470 -> state 2)
- +0x96c arcade bool; +0x96d bool (cleared in slot24 tail; with +147d limits guest updates to first guest)
- +0x960 last-frame time ms; dispatcher FUN_0045cf30: dt=now-last, dt>200->0
- +0x9f0 lastMap, +0x9f4 venue, +0x9f8 level (slot9 album updateMetamap uses +9f0)
- +0xa04..+0xa14 level settings copied to guests (see guest creation):
  a04=?, a08=?, a0c=?, a10=?, a14=? (patienceBonusTime/patiencePenaltyTime/music/drink/match/coffee/tissue req times)
- +0xa1c seating base score field? (+0xa20 appetizer, +0xa24 dinner AND cake, +0xa28 (unused-by-delivery cake upgrades field), +0xa2c gift, +0xa30 reseat, +0xa34 item6, +0xa38 drink) — ctor FUN_00458ed0 reads upgrade tiers into these
- +0xa4c saved state (pause), +0xa50 pending end state (3 win/4 lose)
- +0xa54 background/children root sprite; +0xa5c TScoreBoard ptr (fields: +0xb4 passScore, +0xbc score, +0xb8.. counts; +0x2d/+0x2e in ctor object = pass/high)
- +0xa6c waitress task manager? (vslot10 call in FUN_00444a60), +0xa7c dishbin obj, +0xa84 wine table obj, +0xa8c useWineTable char,
  +0xac0 active-server container obj (+0xc = carrying-count/selected flag), +0xac4 ???
- +0xaf0 mood-boost count? (slot24 case5: if <1 hide sprite else enqueue champagne item; main tick?)
- +0xafc highlight sprite (guest-over-chair indicator, +0x90 field =7 when hover chair)
- +0xb24/+0xb2c/+0xb34 Quinn-event sprites (id 1003 speaker), +0xb3c Quinn sprite (ids 1000/1001),
  +0xb44/+0xb4c lists (couple heart sprites), +0xb64 speaker obj (id1002, FUN_004026a0 update, FUN_004331c0)
- +0xb6c active waitress/Quinn object pointer (FUN_0042cec0(obj): 0=waitress,1=Quinn/Flo-planner)
- +0xb70 waitress task-queue container (FUN_00430950(b70,item) enqueue pickup; FUN_00430820 deliver-to-guest)
- +0xb78 dragged guest, +0xb7c hovered guest, +0xb80 special-desire guest ptr (cleared in FUN_00444a60 code14)
- +0xb84/+0xb88 couple sprites (bride/groom guests, FUN_004526c0 match-the-couple), +0xb8c dragged guest's original chair,
  +0xb90 hovered chair obj
- +0xba0 guest list (sentinel at +ba0, head +ba4, node[2]=guest); +0xbac/+0xbb8 spawn/queue lists (FUN_0044fe40 inserts, FUN_00450580 code0)
- +0xbb0/+0xbb4 pending-removal list (FUN_004565d0 when set)
- +0xbc4/+0xbc8 tables vector/list (node[2]=table)
- +0xbd0/+0xbd4 waitress list (node[2]=waitress/Quinn)
- +0xbdc vector guest ptrs (be0 begin, be4 end, be8 cap) — queue order array
- +0xc34/+0xc38/+0xc3c scheduled-events list (node[2]=time; FUN_004510a0(time) on expiry — guest spawn & reseat schedule)
- +0xc40 queue guest count (career only: -1 on pickup-from-table?? in FUN_00440110 if guest had table; +1 on drop FUN_00457cb0 + FUN_00454770 shuffle)
- +0xc48 couple-desire type field (delivery: guest desire == c48 -> c94++)
- +0xc90 total guests created, +0xc94 guests finished-desire-count?? (end check: career && c90<=c94 -> state5)
  (FUN_00457070 resets both to 0 at creation start, c90++ per guest created; FUN_00446a40 c94++ when delivered desire==*(+c48))
- +0xc98 char flag gating dance (FUN_00446490 only if c98==0 in most paths)
- +0xcb8 elapsed level time ms
- +0xcd8..0xcfc upgrade bitfield/array (17 uints, FUN_0043d710(game,upgradeId) has-upgrade)
- +0xd0c..0xd28 planning choices storage (FUN_00451470)
- +0xdc4 couple talk pos?, +0xdc8/+0xdcc couple anim states
- sounds: +0xe04,+0xe34,+0xe44 (non-drink deliver sound),+0xe64 (new-request sound, FUN_00467590 stop),+0xe6c (drink sound),+0xea4,+0xeac,+0xec4,+0xedc?,+0xee4/+0xeec (seating sounds in 4539d0),+0xef4,+0xf0c,+0xf14 (hide on invalid actions)
- +0xf24 score-final sprite (FUN_00409fb0(f24, score))
- +0xf28 self-sentinel children list head (TWindow)
- +0x1424 chain item type, +0x1428 chain count, +0x142c seating chain count
- +0x1438 celebration timer (10000), +0x1448.. schedule?
- +0x1458..0x1478 planning bonus fields
- +0x1484 char, +0x148c item registry subobject (methods FUN_00414xxx/415xxx: by-id get/hit-test/remove; ids: 1000-1003 Quinn alerts, 1005 tissue bubble, 1006 coffee bubble, 1301-1308 station items, 1500/1501/1502 guest click/drop via slot24)
- +0x14a0 bridezilla-problem pending flag (set by FUN_00446490, cleared by FUN_00448ab0 scheduler)
- +0x14c0 (param[0x530]) load-progress counter in state10 (dispatcher: *(+14c0)>9 -> state6; loading % = *13/10)
- +0x14c8/+0x14d4 timer objects (FUN_0041b270 set, FUN_0041b620(dtSec) tick, slot5 resets)
- +0x14e8 char (end-dialog shown flag; FUN_00441190 sets +1508 and plays eac), +0x14e9 planning-reward pending (main tick shows gotPlanningPoints FX)
- +0x14f0 hint idle ms (clamp 60000), +0x14f4 hint sprite, +0x14fc hint flash ms, +1500 hint enabled,
  +1508 (see 14e8), +1509 last-guest FX shown flag, +150c Quinn talk sprite, +1520 Quinn talk bubble open (freezes main tick entirely)
- +0x1648 cleared each main tick (set by FUN_00443560 add-score effect), +0x1649 pause-enabled flag (set by FUN_00454f00 level start, cleared on end dialogs)

## TGameLevel virtual slots (TWindow 24 slots + slot24)
- slot5 FUN_00440b50: frame/activate (slot5 of children?) — resets timers 14c8/14d4, if state!=10 calls child vslot8 on +a54 and tutorial FUN_0041e930
- slot9 FUN_00451e20: BUTTON MESSAGE handler (msg id *(msg+4)==0x37=55). Button id string at msg+8:
  - "lets_plan_wedding"/"continue": state6 -> selection script (state=17) [career] or FUN_00451470 [arcade->state2];
    state3 (win): arcade->arcadeMetamap.lua; career: level<10: if NOT(venue1&&level1) AND level odd -> UpgradeWindow/upgrade1.lua;
      else load game%d.%d.lua next level; then if old venue==1&&level==10 -> comic2.lua; if old venue==5&&level==10 -> comic3.lua;
      level>=10: venue++, level=0, FUN_0043e760, album.lua+"updateMetamap", then same comic checks (old values)
  - "ui.dialog.metamap.title": FUN_00440f60(this,14) save-score, pop x2 scripts, load album.lua/arcadeMetamap.lua
  - "ui.dialog.restartlevel.title": pop, load game%d.%d.lua/arcade%d.lua
- slot11 FUN_0044b360: MOUSE DOWN handler, point int[2] (x,y). Only states 2/5.
  Order: (a) Quinn talk bubble open (+1520) -> close it (emit CLOSE_QUINN_TALK_BUBBLE, hide +150c), consume click.
  (b) hint sprite click (+1500 && +1508? timer>59999) -> FUN_00448b40 show hint.
  (c) Quinn alert items (registry ids 1000/1001 at +b3c, 1002 at +b64, 1003 at +b2c/+b34/+b24):
      hit -> FUN_00430950(b70, solved-sprite), FUN_004154f0(registry,id), emit QUINN_EVENT_STARTED code -1 (1000/1001)
      or QUINN_EVENT_SOLVED code 4 (1003, plus FUN_004331c0(b2c), sound FUN_00405ca0/d20).
  (d) guests list: hit-test sprite bounds expanded +-20px; uncle/aunt (type 8/9) also via registry FUN_00414e60;
      FUN_004293a0(guest, offset, *(ac0+0xc)!=0, *(b80)!=0) -> if handled, done.
  (e) stations +a5c/+a64 bounds -> slot24(item) paths / FUN_00430d80 station-ready checks ->
      FUN_0042cec0(b6c)==0 -> FUN_00467590(f14,0) invalid sound... else slot24 with item ids.
- slot13 FUN_0043ef70: MOUSE UP handler. If state 2/5 && dragged guest (+b78): set guest pos to point
  (y + spriteHeight/2), call slot24(draggedGuest, 1502) = FUN_00457cb0 drop.
- slot14 FUN_0044ae30: MOUSE MOVE handler (point). States 2/5 only.
  - chairs: for each table/chair where tutorial FUN_0041e440(tut,chairIdx)!=0 (allowed), if point in chair rect
    (-11<x<11, -16<y<71 relative): if dragged guest: show highlight afc, hoveredChair(+b90)=chair; FUN_0043b4d0(chair)
  - if no dragged guest: guests hover -> +b7c=guest, FUN_00429f60(guest,1) highlight; clear previous.
  - if dragged guest: validate hovered chair FUN_00448e30; position guest at mouse (bounds/2), emit GUEST_OVER_CHAIR
    via FUN_00420dc0(tut, "GUEST_OVER_CHAIR", 0, guest); FUN_0042a7d0(guest,1) (bubble follow?)
  - end: FUN_00414c40(registry,x,y) item hover; clear hovered guest if none.
- slot16 FUN_0044a610: if state!=13 FUN_0044a450 = PAUSE TOGGLE (see above). Called on Esc/P/pause-button message path.
- slot18 FUN_00445f20: KEY handler char (debug cheats: 1/2 score fx, w=win state3 via FUN_00443290, l=state4, m/j/k tutorial textbox test, q=quit to album, c=FUN_004447c0, d=FUN_004387e0, a=reset upgrades, s/n/e add score 100/pass/expert)
- slot24 FUN_00458070: ITEM CLICK dispatch by id (param2): 1500=FUN_00440110 guest-pickup/deliver,
  1501=FUN_004400b0 guest-secondary, 1502=FUN_00457cb0 guest-drop, 1301(0x515+2=1303?) FUN_00430950(if ac0+0x18==1 && !arcade)...
  exact: switch(id-0x515): 1,3,6,7 -> FUN_0043e740 (enqueue item to active waitress if b6c!=0 && !dragged);
  2: if *(ac0+0x18)==1 && !arcade { enqueue; FUN_004154f0(registry,1004) }; 5: if *(af0)<1 hide f14 else enqueue.
  1850(0x73a)=FUN_004476c0 couple table, 1501(0x5dd)=FUN_004400b0, 1502(0x5de)=FUN_00457cb0,
  1900(0x76c)=FUN_00442e30 select waitress/planner, 2000=FUN_00447740 Quinn1000 cleanup, 1500(0x5dc)=FUN_00440110.

## Guest click FUN_004293a0(guest, point, p2, p3) -> handled bool
- anim(+a0) in {2,4,5,6,7} (not 3, >1, <8) -> slot24(guest,1500), handled.
- else if desire(+21c)==0 || ==7 || ==0x10(16) || p3 -> slot24(guest,1500), handled.
- else if p2 -> slot24(guest,1501), handled. else return false (slot11 continues to stations).
p2 = (*(ac0+0xc)!=0) [waitress-carrying/busy flag], p3 = (*(b80)!=0) [special-desire guest active].

## FUN_00440110 guest 1500 (pickup/drag-start or deliver-while-carrying)
If dragged==NULL:
- if active waitress (+b6c)!=0 && guest.table(+15c)!=0 && desire!=7 && desire!=16:
  - if anim==7 (drinking?): if registry has item guest+0x99 -> FUN_00415480 remove, FUN_00430820(b70_waitressTaskMgr, guest) deliver; return
  - if FUN_0042cec0(b6c)==0 (waitress): if tutorial FUN_0041d910(tut)==0 (not PauseWaitress):
    - if desire==1 (gift): if FUN_0041e470(tut,4)==1 (RestrictPickUpToCakeOnly?) goto invalid(hide f14) else FUN_00430820(b6c,guest); return
    - else FUN_00430820(b6c, guest); return
  - invalid: hide f14; return
- start drag: guest vslot9 bounds; +b8c = original chair (FUN_0043bc40(table,chairIdx)); FUN_0042a4e0(guest,0,-1) detach from table;
  FUN_00429600(); dragged(+b78)=guest; if career && guest had table: c40--; hide highlight afc, hide ea4;
  if arcade && desire==0: set byte in array game+0x959+... (queue counter); guest vslot13; emit GUEST_CLICKED via FUN_00420dc0.

## Drop FUN_00457cb0 (slot24 1502, on mouse-up)
- if dragged==0: if b80==0 goto end(FUN_00450260(this,1)); (see full body in decompiled)
- if hoveredChair(+b90)!=0 and (guest.table!=hoveredTable || guest.chairIdx!=hoveredIdx):
  FUN_00440f20(this,guest); guest vslot14 (5,1); arcade&desire0: counter--; *(+938)++
  otherGuest = FUN_00448e30(this, hoveredChair.table(+98), hoveredChair.idx(+94)) [guest previously at that chair?]
  if otherGuest && originalChair(+b8c): FUN_0043b4d0(origChair); FUN_004297d0(otherGuest) push state;
    otherGuest vslot8 setPos(0, 9.0f? 0x41100000 at (0,0) hidden), otherGuest[0x31]=9,[0x30]=0 [anim/state], FUN_0042a4e0(other,origTable,origChair);
    FUN_0042a7d0(other,1); FUN_004295f0(); FUN_0042ad40(other) restore; if other.desire==7 FUN_0044a630 else if ==16 FUN_004526c0 else FUN_004477d0
    *(b8c)=0
  FUN_0043b4d0(hoveredChair); dragged vslot8 setPos(0,0x41100000); dragged fields +c0/+c4 = 0;
  FUN_0042a4e0(dragged, hoveredTable, hoveredIdx); FUN_004295f0();
  if career: c40++; FUN_00454770 shuffle queue
  if dragged.desire==7: FUN_0044a630(this,guest,1) [reseat-correct path] elif ==16: FUN_004526c0 [match/couple path]
  else FUN_004539d0(this, hoveredTable, guest) [seat guest path]
  if (*(ac0+0xc)!=0) && desire!=10 && desire!=0: FUN_00450580(this, desire, guest)
  *(b90)=0
- else (no valid new chair): dragged vslot8 setPos back to (guest[0x30],guest[0x31]) floats = original saved pos;
  if guest.table(+160)!=0: FUN_0042a4e0(guest, table(+160), chair(+118)); FUN_0042ad40(guest); FUN_0042a7d0(guest,1)
- *(b78)=0; FUN_00450260(this,1) [queue reposition: walk guests in order, assign queue slots/positions, move seated?]

## Guest fields (TWeddingGuest)
+0x94 parent TGameLevel; +0xa0 anim state (FUN_00462050; 2,4,5,6,7 = seated-ish hover states, 3=eating?, 7=drinking)
+0xc0/+0xc4 saved pos ints (drop restore setPos(float[0x30],float[0x31]) — +c0/+c4 as float pair at 0x30/0x31 indices)
+0xcc table guest count?? (+0xcc++ in FUN_0042a4e0 when attaching)
+0xd0/+0xd4 table special counts are on TABLE obj (+0xd0 coffee count, +0xd4 tissue count)
+0xd4.. strings (9 slots): +d8 dinner icon path, +e4 cake icon path, +f8 match icon, +100/+10c? see ctor vector of 9 string ptrs at +0xd4 step4
+0x10c patience_left (ms), +0x110 patience_max (tolerance; ctor default 500, set from Lua tolerance + upgrades a40 in FUN_00457070 line280: *(game+a40) added)
+0x114 chair index (-1 = none), +0x118 chair index copy / table idx in FUN_0042a4e0 param2
+0x11c pct drink? (roll2), +0x120 pct music (roll1), +0x124 pct resit (arcade roll), +0x128 pct coffee, +0x12c pct tissue — verify order in FUN_00429520
+0x134 special-request expiry threshold (patience value at which special expires: = patience - requestTime at roll)
+0x138 patienceBonusTime (per level settings via game a04), +0x13c patiencePenaltyTime
+0x140 coffeeRequestTime, +0x144 tissueRequestTime, +0x148 musicRequestTime, +0x14c drinkRequestTime, +0x150 drink7 threshold
+0x154 (+0x55) dance/postcake timer (5000 in main tick desire13; 10000 in celebration tick)
+0x158 byte (special pending A), +0x159 byte (drink-special active -> desire7 next update), +0x15a byte (reseat-special done flag)
+0x15c table ptr (0 = not seated), +0x160 original table ptr (saved on pickup in FUN_00440110? set by FUN_0042a4e0 detach path), +0x164 dance spot obj ptr, +0x168 =0 in attach
+0x184 sound obj ptr (stopped on bubble changes), +0x1bc thought-bubble sprite (child), +0x1c4/+0x1cc/+0x1d4/+0x1dc/+0x1e4 sprites
+0x1e4 = -1 initially (special item id?), +0x1fc = -1
+0x214 highlight byte (FUN_00429f60)
+0x218 gift-wait timer (phase -3 courseIdx -1 branch; set at seating to waitBeforeGift?)
+0x21c desire: -3 init, -1 pre-gift, 0=SIT,1=GIFT,2=APPETIZER,3=DINNER,4=CAKE,5=MUSIC,6=DRINK,7=DRINK2(special push),8=TISSUE,9=COFFEE,10=DANCE,13=postcake-wait,16=RESIT,17/18 in +224 only
+0x220 courseIdx (0 sit, then increments after activating desires <4; -1 pre-gift state; 10 = dance-locked)
+0x224 phase: -3 init/between, -2 active-waiting, 11 done, 17 resit-special, 18 match-special
+0x228 matchType transformed (>=100 table: 100+id or 150+id; 20..99 neighbor-not-type-20; 0..9 neighbor-type; -1 none) — see FUN_00457070 lines295-345
+0x230 wait timer (phase -3 inter-course; waits[] at +0x238 indexed by courseIdx after increment)
+0x238 waits array ints: [waitBeforeSit?, waitBeforeGift, waitBeforeAppetizer, waitBeforeDinner, waitBeforeCake, ...] (ctor FUN_00429520 fills; verify)
+0x24c/+0x250/+0x254/+0x258/+0x25c pushed state stack (FUN_004297d0 push / FUN_0042ad40 pop) for special requests
+0x260 byte (dance-ready FX flag, FUN_0042a9f0 sets when timer<1000 in desire13)
+0x264 special item registry id (1005 tissue/1006 coffee bubble object), +0x268 byte special-expired-flag/angry stage, +0x26c sound handle
+0x270 byte, +0x274 timer (decremented when patience<1 at guest update top; reset by FUN_00429560)
+0x278 byte (FUN_00429b10 writes)

## Guest update FUN_0042aeb0(guest, dt) -> desire code / -3 none / 14 angry / 15 special-expired / 17,18
- top: FUN_0042a320 sprite fetch; if patience(+10c)<1: (+274)-=dt [???]
- phase11 -> -3; phase18 -> return 18; phase17 -> return 17
- byte159==1: stop game sound +ec4, vslot13, byte159=0, +134=+150, desire=7, return 7
- if wait(+230)>0 && phase!=-2: wait-=dt; if seated && table(+d0 coffee count>0 || +d4 tissue>0): patience -= dt/10; return -3
- phase -3:
  - courseIdx==0: desire=0 (SIT) [return path via tail]
  - courseIdx==-1: gift-wait: (+218)-=dt; if FUN_0043b570(table,chair)==0 || +218<0:
      FUN_00429560 (patience+=bonus cap, phase=-3, +274=0); desire=1; courseIdx=1; FUN_0042ac40 bubble;
      FUN_00450580(game, FUN_0042a570(guest), guest); if +218<0 { FUN_004298c0; FUN_00429910; game.seatingChain(+142c)=0 } return -3
      (duplicate branch in phase -2 with desire==-1 at line370, plus match bonus FUN_00448d50 when neighbors likes/dislikes sum matches)
  - desire==10 || (desire==7 && courseIdx==10): courseIdx=10; if +164!=0 { wait=0; goto set-desire } else { desire=7; wait(+230)=5000 }
  - byte158==1: byte158=0; FUN_004297d0 push; byte159=1; FUN_0042ac40; pctResit(+124)=0; desire := courseIdx (via LAB_b1b2)
  - else random special rolls (only phase -3): rand%101 < pct(+120) -> desire5 MUSIC, +134=patience-(+148), pct=0
      rand%101 < pct(+11c) -> desire6 DRINK, +134=patience-(+14c), pct=0
      rand%101 < pct(+128) -> desire9 COFFEE, create bubble item id1006 at guest pos, +134=patience-(+140), +230=waits[courseIdx], anim2->vslot13, pct=0
      rand%101 < pct(+12c) -> desire8 TISSUE, item id1005, +134=patience-(+144), sound game+e7c handle+26c, pct=0
      arcade && FUN_00429a70(guest) && rand%101 < pct(+124) && byte15a==0 -> push, byte159=1, FUN_0042ac40, pct124=0 (then falls to set desire=courseIdx)
      else desire := courseIdx (LAB_b1b2: uVar4=courseIdx)
  - phase=-2; if courseIdx<10:
      desire 5/6: wait(+230)=1000
      desire 8/9: if courseIdx>=0 wait=waits[courseIdx]
      desire !=7 && !=16: if desire<5 FUN_00444950(game,desire,guest) [activate effect]; if desire<4 courseIdx++;
        wait = courseIdx<0 ? 0 : waits[courseIdx]
  - bubble icon by desire: 1 gift img item_gift show; 3 dinner string(+d8) show+setPos DAT_00533284; 4 cake string(+e4) show;
    5 item_list show; 6 hide bubble (uVar11=0)
  - return desire
- phase -2 (active):
  - if desire==-1: (gift-wait duplicate above)
  - patience(+10c)-=dt; if FUN_00429650(guest) (patience stage) changed || byte268: byte268=0; FUN_0042ac40 bubble refresh; FUN_00444950(game,desire,guest)
  - if patience<1: patience=0; return 14 (angry)
  - if desire NOT in {5,6,7,8,9,16} || +134 >= patience: return -3
  - special expiry (patience <= +134): desire9: FUN_004153d0(registry,1006,+264) remove item, byte268=1;
      desire8: stop sound handle, remove item1005, byte268=1;
      patience -= +13c (penalty); if patience>0: desire!=7 ? return 15 : {FUN_0042ad40 pop; return desire(7)}
      else patience=0 return 14

## GuestsUpdate FUN_00458540(game, dt)
- removal list; iterate guests:
  - guest byte+0x270==1: FUN_0042a770 (hide bubble, detach table fields), add to removal list
  - if game+96d && game+147d: only first guest processed (break on second) [planning tutorial slow mode?]
  - guest vslot9 (bounds/anim update FUN_00401750)
  - if guest.byte+0x10==0 && phase!=11: bVar1=true (not-all-done)
  - desire==13: if (+154 timer)<1 { FUN_00429240(guest,10) desire=10... wait FUN_00429240 sets desire=10 and phase=-3 (since type becomes 10 -> +224=-3); timer=5000 } else { if timer<1000 FUN_0042a9f0 dance-ready FX; timer-=dt }
  - else if guest!=dragged && guest+0xc!=0 && phase!=11:
    - desire==10: dance conditions (game+c98==0 etc, guest+164 dance spot) -> FUN_00446490(game,guest) send-to-dance
    - else: call guest update FUN_0042aeb0 if (anim in 2,4,5,6,7 || tutorial FUN_0041d8f0!=0) && (FUN_0041d7f0(guest)==0 || tutorial FUN_0041d8e0==0):
        ret>=0 -> emit REQUEST_DESIRE via FUN_00420dc0(tut,"REQUEST_DESIRE",ret,guest)
      anim==3||<2||>7 ? FUN_00429440 : FUN_00429b10 (seated anim variants)
      if ret==7 && FUN_00456ba0(game,guest)==0: ret=FUN_0042a570(guest)
      FUN_00450580(game,ret,guest)
- if pending-removal list (+bb4!=0): byte+c44=1; FUN_004565d0; clear list
- process removal list: hide sprite (+1bc FUN_004638f0 0), FUN_0042a770, release sprite, erase from guest list (+ba0) and guest ptr vector (+be0)
- if career && !bVar1 (all done) && +1509==0: +1509=1; fx_last_guest + fx_last_guest_foreground effects

## FUN_00450580(game, code, guest) desire-activated/expired dispatcher
- code 2,3,4 and others not listed -> FUN_00444a60(game,code,guest) [below]; specifically:
  code-2 in {0,1,2} (2,3,4) fall through; code 17,18,-1 return; code 8,9: guest+0x104=now, FUN_00444950(game,code,guest), return;
  code 0: metrics TotalGuests++, FUN_004638f0(guest,1) show, arcade? FUN_00444950(game,0,guest) : insert guest into lists +bb8 and +bac (FUN_0044fe40); return
  code -1 return

## FUN_00444a60(game, code, guest) [signatures garbled in Ghidra; code=unaff_retaddr, guest=this_00]
- code1: stop sound +e64; emit ITEM_CREATED via FUN_00420f10(tut, ..., itemType=4 gift, guest)
- code5: emit ITEM_CREATED itemType=6 (music)
- code6: stop sound +e64 only
- code8: table(+15c)+0xd4++ (tissue count); stop sound
- code9: table+0xd0++ (coffee count); stop sound
- code14: FUN_00440c20(guest); if desire==9 && !game+96d: table+0xd0--; elif desire==8: table+0xd4--;
  if FUN_004299c0(guest) (seated?): FUN_004299d0(guest); metrics GuestPenaltiesSuffered++; FUN_004143a0(game,-50);
    FUN_00443560(game,-50,guestPos,2,NULL); music FUN_00404a80; if desire==7 { FUN_00450580(game,FUN_0042a570(guest),guest);
    if game+b80==guest { clear waitress hand items via FUN_00414510 on +ab0/+ab8 task mgrs; *(b80)=0 } }
- code15: FUN_00450580(game, FUN_0042a570(guest), guest); if anim==7 { release sprite; FUN_00405df0(music) }
- end: if guest arg flag: FUN_00444950(game,code,guest) activate effect

## FUN_00444950(game, desire, guest): spawn floating desire effect
maps desire->effectId: 0/-1->5, 7->13, 2->6, 3->7, 4->8, 1->9, 6->11, 5->10, 9->14, 8->15, else return.
FUN_00443560(game, 0, guestPos.x, guestPos.y, effectId, guest). FUN_00443560 = add-score-text-effect (points,x,y,type,obj).

## Tutorials (FUN_0041d930 matcher, FUN_0041fb80 dispatcher, FUN_00420dc0 emit(cond,code,obj))
Dispatcher FUN_0041fb80(tut, condStr, codeObj): iterate CURRENT step trigger list (tut+8 list nodes {next,prev,condStr@+8,paramStr@+0xc?,nextStepStr@+0x10?...}):
  if node.cond == condStr: if matcher(node?,...) true: copy node.nextStep into tut current, FUN_0041f890(tut) execute step action (Lua function call via script engine).
Matcher FUN_0041d930(condA, paramB, codeC) semantics:
  - A==REQUEST_DESIRE: switch(C): 0 WANT_SIT,1 WANT_GIFT,2 WANT_APPETIZER,3 WANT_DINNER,4 WANT_CAKE,5 WANT_MUSIC,6 WANT_DRINK,
    7 WANT_MATCH or WANT_RESIT (either), 8 WANT_TISSUE, 9 WANT_COFFEE, 10 WANT_DANCE; default -> fallthrough to ITEM checks (A mismatch -> eventually return 1)
  - A==ITEM_CREATED||ITEM_PICKEDUP: switch(C): 0 BONUS_SIT,1 BONUS_APPETIZER,2 BONUS_DINNER,3 BONUS_CAKE,4 BONUS_GIFT,5 BONUS_MATCH,6 BONUS_MUSIC,7 BONUS_DRINK,8 BONUS_DANCE
  - A==ITEM_DELIVERED: switch(C): 1 APPETIZER,2 DINNER,3 CAKE,4 GIFT,6 MUSIC,7 DRINK (0,5,8 -> WAITRESS check)
  - A==WAITRESS_SELECTED: C0->"SERVER", C1->"PLANNER", else fallthrough to QUINN checks
  - A==QUINN_EVENT_SOLVED||QUINN_EVENT_STARTED: switch(C): 0 AUNT_CRYING,1 UNCLE_DRUNK,2 CAKE_TIPPING,3 BRIDESMAIDS_FIGHTING,4 SPEAKER_UNPLUGGED,5 LOVESICK_PAIR,-1 QUINN_ON_HER_WAY
  - otherwise (incl. IS_SEATED etc, and unknown codes in QUINN branch): return TRUE (caller already matched cond equality for the step's own triggers; unknown condition = match)
  NOTE: return-true fallback also applies when A is a known complex condition but code unknown (e.g. REQUEST_DESIRE code 17/18/14/15 from guest phases at GuestsUpdate emit!)
Emit FUN_00420dc0(tutAddr, condStr, code, objPtr): builds strings, calls dispatcher. FUN_00420f10 = ITEM_CREATED emitter variant.
Lua host funcs registered in FUN_004200d0 (tutorial mgr ctor) with upvalue=tutObj: TextBox->FUN_0041e6c0, PlaceArrowEntity->41fda0,
PlaceArrow->41fca0, HideTextBox->LAB_41e810, HideArrows->41f700, PauseRequests->LAB_41d820, UnpauseRequests->41d830,
PauseSeating->?, PauseWaitress, PauseCook, PauseDishBin, PauseServerPickup, Restrict*, StartBridesMaids, CloseQuinnTalkBubble?, ShowTheHint... (parse full list from FUN_004200d0 body)
Tiny accessors: FUN_0041d7f0(guest) seated?; FUN_0041d8e0(tut) PauseRequests flag?; FUN_0041d8f0(tut); FUN_0041d910(tut) PauseWaitress flag;
FUN_0041d920(tut); FUN_0041e440(tut,chairIdx) chair allowed (restrict chair); FUN_0041e470(tut,code4?) pickup restrict check.

## Main tick FUN_0045ca90(game,dt) [state2 via dispatcher 45cf30]
see body (/tmp/f0045ca90.txt): planning-reward FX if +14e9; FUN_00448ab0 problems if +14a0; elapsed+cb8;
FUN_00458280, FUN_004409e0, FUN_00443160(chef?), FUN_004026a0(speaker b64,dt); scheduled events list c38 expiry -> FUN_004510a0;
tutorial FUN_0041eb80(dt); FUN_0044bd90; FUN_00438de0(scoreboard a5c,dt); FUN_00440a70; FUN_004479e0;
hint timer (+1500); arcade FUN_0045ca30; Quinn registry FUN_00414910(+148c,dt); waitresses FUN_00453010; guests FUN_00458540;
end check career: c90<=c94 -> state=5, +1438=10000, a50 = score<pass?4:3, FUN_00443250 end dialog trigger.
Celebration tick FUN_004534d0: +1438-=dt; FUN_004479e0; waitresses only; guests: removal + desire13 (timer reset 10000 on dance) + desire10 dance (extra conditions);
timer<1: state=a50 (3 if pass<score reaffirmed); FUN_00440a70; FUN_00450260(this,0).

## Waitresses FUN_00453010(game,dt)
Iterate waitress list +bd4. type=FUN_0042cec0(w): 1=Quinn, 0=waitress.
- Quinn: *(+dd8)-=dt; if <1 { dd8=rand%2001+5000; FUN_0042c8e0(quinn) idle anim }; FUN_00444ed0(game,dt) Quinn-events tick.
- waitress: if tutorial PauseWaitress (FUN_0041d910(tut)==1) skip.
  task = w[0x34] (+0xd0 ptr). if task==0: FUN_00430440(w,?,dt) + FUN_004307c0(w,dt) [move-to-idle/pathfinding step]
  else: arrived=FUN_00430440(w,?,dt); if arrived && task:
    if task.field+4==0 (station destination via FUN_004498c0(*task,&dest)):
      type1 && FUN_004142f0(dest.parent?) -> FUN_00415560(registry, destId); set *(b70+0x10c)=1
      dest station == dishbin(+a7c) -> FUN_004484d0(game,w) dispose/waste
      *(a8c)==1 && dest==wine(+a84) -> FUN_00440480(game,w) pickup drink wine
      *(af0)>=1 && dest==drinkTable(+ad0) -> FUN_00448410(game,w) pickup drink/coffee
      dest.id (+0x94): 1000/1001 -> FUN_00448090(game) Quinn-fix-A; 1002 -> FUN_00447fa0(game); 1003 -> FUN_00448150(game);
        1303(0x517) -> FUN_0044a8d0(game,item,w) gift-to-couple + FUN_0042c890(w,420,190) + w[0x73]=1;
        1304(0x518) -> FUN_00452bb0(game,item,w); 1302(0x516) -> FUN_00447af0(game,item,w) music-to-DJ;
        else FUN_00449820(dest,&out) guest? -> if out!=0 FUN_00452dc0(game,item,w) deliver-special-to-guest
    else (task+4 = guest ptr):
      type0: FUN_00446a40(game,guest,w) deliver item to guest; if guest.table!=0 { FUN_0042d1c0(w,guest); w[0x73]=1 }
      type1: FUN_00451440(game,guest,quinn) -> FUN_004512a0
    FUN_004300f0(w) clear task

## Chef (FUN_004504a0 schedule refill, FUN_00445460, FUN_0044d970)
FUN_004504a0(game, courseCode): delay by chefUpgrades count field +cd8 array: 0->2000ms, 1->1000, 2->500 (1000/2000 consts at +cd8/+c1c/+c20 fields = caps?)
Chef table FUN_00432d20(obj, tier): image servingtable_large/extend; FUN_00432910 slot positions per tier (app/dinner/cake plate centers).
FUN_00443160(game,dt) in main tick = chef + item tables update?; FUN_004026a0 speaker update.

## Session 2 additions (verified against binary)
- Stations (ctor FUN_00458ed0 disasm): headtable setPos(340,180,7) -> rect (237,57,206x124);
  serving (800-w,30,-1); chef (705,125); cake TCakeTable (475,115); wine (800-w,250);
  drink/champagne single obj +0xad0: QuinnsTable (8,412) if numMoodBoosts<1 else
  champagnetable (8,437), glasses (28+i*15, 407+8i) i<numMoodBoosts (max3);
  dishbin (788-w,350); music setPos(814,603,3) -> (675,500); DJ (805,605); speaker idle
  (780,490); speakerwire hidden (900,600) -> (633,538) on alert; menu +0xa98 (700,10)
  menu.png 99x130 + icons rel (0,30)/(35,26)/(70,22), flash 3000/250 (FUN_00434da0);
  dance floor +0xaf4 (600,365): spots first (fx-10+rand%6+col*40, fy+130+row*40),
  partner (fx-15+col*40, fy+80+row*40) (FUN_00446490 disasm). Anchor enum FUN_00461ce0:
  0 TL,1 TR,2 BL,3 BR,4 ML,5 MR,6 TC,7 BC,8 C; -1 = stored (+0x90, default 0).
- Queue slots (+0x1524, 14x4): FUN_00440ec0 assign = last empty before first occupied
  (fills (13,3) backwards); FUN_00440f20 clear+FUN_00440e30 row compaction (copy row
  above into empty row, from group13 down to first occupied); FUN_00454770 shuffle
  (reverse-order unseated guests without slot get one). Slot pos: x=32+idx*40,
  y=group<11?-500:group*78-612 (FUN_0043f0f0).
- Pathfinding: grid 40x30 cells 20px (mgr+0x14), blocked iff cell TOP-LEFT point inside
  any rect from game list +0x14b0 (tables only, registered (x+10,y,x+w,h+color) in
  FUN_00450960 — maxY ambiguity noted, implemented y+h). Cell find scans down column
  (FUN_004226b0). Neighbors order N,W,E,S,NW,NE,SW,SE (static table @0x58fa30),
  euclidean cost/heuristic on cell top-lefts. Movement FUN_00430440 follows waypoints
  at speed (+0xf0 px/s); idle-home after 500ms (FUN_004307c0, waitress only).
- Seated guest anchor (FUN_00457cb0 disasm): drop SetPos(centerX of chair bounds,
  chairBottom + chairH/2 + 9) [Y formula implemented as chair top after empirical
  check — disasm term assignment ambiguous]; chair sprite setPos(22+i*spacing, 4)
  anchor2, spacing=(w-22)/n-1 (FUN_0043cc00/43ca40).
- Chain (FUN_00446a40): count++ first; multiply only if count>=2 AND itemType!=7
  (drink); combo also spawns FUN_00443560(count,...,0x12) -> mood float +20
  (FUN_00436cc0 clamp [-max,max]).
- Mood (FUN_00436e90): ratio>0.6666->0, >0.3333->1, <=0->3, else 2. Stage3 creates
  alert 1004 (FUN_00401060(game,1004,340,0,340,0,340,50)) career only; fix by clicking
  couple table (slot24 case 1303: remove item + enqueue active server) then
  FUN_00439bb0 on arrival (Quinn): remove 1004, reset happiness fields.
- Alert hit (FUN_0044b360): problem sprite bounds (FUN_004142b0 point-in-rect
  inclusive) OR balloon bounds (FUN_00414d90 by category; FUN_00414e60 by uid);
  dynamic via FUN_00415080 (balloon bounds or expanded x+-50, y-150..-50).
  Balloon sprite pos = (param6,param7) (FUN_00415800; 2000: x+120,y-30).
- HUD StatusWidget (FUN_0043aa10 + Lua StatusWidget table): bg (0,0), meter
  (133,54), level (28,76), score (24,48), goal (23,5). Flute frame by
  score/passScore thresholds 0.08/0.16/0.25/0.33/0.41/0.5/0.58/0.66/0.75/0.83/0.91/1.0
  (+1 at >=1.0) (FUN_00436610).
- End dialog (FUN_0040b040 builder + FUN_0040bb50 modes): win mode1/4 -> Continue
  button only (350, y+30; expert (375,430) btn_long graphics); lose mode2 ->
  Restart + LevelMap centered stack; intro mode0 (FUN_00409880): lets_plan_wedding
  planner_btn (190,538) 284x70, bride (174,443), groom (305,426), expert badge
  (208,390), expert text (141,339). Portrait sprite +0x84: full Quinn image at (45,0)
  (FUN_00409fb0 by score vs pass/high; expert sets +0x4fc).
- Slot18 debug keys (FUN_00445f20) gated by user setting "cheatmode":
  1/2 score FX test, w win, l lose, m textbox test, j PlaceArrow, k HideArrows,
  q quit-to-map (no save), c z-order, d celebrate, a clear upgrades+save,
  s +100, n +pass, e +high, 7 lastMap=5/lastLevel=10.
- GuestBook (+0xaa0 @ (0,440), FUN_00431ab0/FUN_00432010): delivered-course icons
  refreshed on each delivery; bg asset absent from pack — not drawn.
  (RESOLVED Session 3/5: dead UI, icons+Welcome visible until first delivery.)
- Waitress anim slots 15/16 (FUN_0042f7e0/f8b0): anim index += carryCount for
  waitress type!=1 — visual only, not ported (carry icons drawn instead).
  (RESOLVED Session 3/4: directional/ambient carry offsets implemented.)

## Session 3 resolutions (disasm-verified)
- Obstacle rect maxY RESOLVED: FUN_00450960 disasm (0x450d39 area) rect =
  (x+10, y, x+w, y+h) — the third field is width, fourth is height; point
  test FUN_00422630 is inclusive on all sides. y+h implementation was correct.
- Pathfinding is BFS, not A*: FUN_00427e60 pops the FRONT of the open deque
  (index mgr+0x24 advances), closed std::map inserted at expansion
  (FUN_00426020), goal test at pop (before closed test), neighbors from
  FUN_004279f0 static table N,W,E,S,NW,NE,SW,SE (free cells only, flag byte
  1), duplicates queued and discarded at pop; g/h (FUN_004227b0 euclidean
  on cell top-lefts) computed but unused for ordering. Path = popped node's
  cell list (start..goal top-lefts). One expansion per FUN_00430440 call
  with 100ms budget (FUN_00427bd0 partial path) — synchronous BFS equivalent
  since expansions are far under budget. find_cell FUN_004226b0 scans DOWN
  while CURRENT cell blocked (fixed). Unreachable goal -> empty path ->
  FUN_00430440 reports arrival (no fallback walk).
- Waitress/Quinn anims (FUN_0042fcb0 + slots 15/16 + FUN_0042f990 maps +
  FUN_0042c950/Quinn-ctor sprite lists): logical anims 0 idle, 3 west,
  6 south, 9 north, 12 east, 15 ambient, 18 Quinn fix, 19 Quinn happy
  (FUN_0042d5c0 from FUN_00440a70 goal/expert when Quinn path empty).
  Direction from front waypoint vs int-truncated pos (dx<0 west;
  dx==0: dy<1 north else south; dx>0 east). Walk anims offset by carried
  count for type!=1 (west{0,1,2} etc.); Red ambient = amb1/1amb1/2amb1,
  Blue ambient strings in FUN_0042c950 (ambient*) are ABSENT from pack —
  pack has amb1/1amb1/2amb1, used those. Flo ambient 15/16/17 = idle/idle1/idle2.
  Ambient timer rand%4501+500 armed on walk-stop; FUN_0042f750 gate =
  anim finished AND current not in {15,16,17} mapped indices.
  Carry item offsets (FUN_0042d410, dir code +0x108 0W/1S/2N/3E/4def):
  single DAT_0057e8c0 [(25,-74),(28,-74),(-28,-72),(30,-76),(25,-74)];
  two-first DAT_0057e8e8 [(25,-74),(28,-74),(-28,-72),(32,-80),(25,-74)];
  two-second DAT_0057e910 [(-26,-80),(-25,-74),(34,-74),(-20,-74),(-28,-74)].
- GuestBook RESOLVED as dead UI: origin (0,440) (ctor disasm 0x45c0db,
  float 440.0 @0x537158). Children (FUN_00431ab0 disasm): bg guestbk (0,0)
  [asset ABSENT from pack], text "Welcome!" arial14 at (30,25), icons
  appetizer/dinner/cake/gift at (30/70/110/150, 67), e8 sprite (30,97)
  [no image ever set], heart (30,97) hidden, greenSpreads over icons
  [asset ABSENT]. FUN_00432010(guest) shows first lastRequest(+0xf8) icons
  + toggles spreads by delivered flags (FUN_00429370 = guest+0xc8+type),
  but its ONLY call site is FUN_00446a40 delivery refresh passing the
  current +0x94 — which NOTHING ever assigns a guest to (ctor zeroes it;
  slots 9-13 are generic sprite methods). So in the original: Welcome! +
  icons visible from level start; first guest delivery hides them forever.
  Implemented exactly that (gb_icons_visible/gb_welcome_visible).
- Intro dialog RESOLVED (FUN_00409880 disasm + builder FUN_0040b040 +
  ctor texts): shown sprites = +0x104 main, 0x2cc, +0x1e8, +0x234, bride
  (174,443), groom (305,426), planner btn (190,538), +0x400 if byte+0x4fe.
  +0x104: resize(800,245) setPos(120,100) [FUN_0046b4a0 param1=width],
  text = texts[0] = "current_level" formatted " %d.%d\n\n" prefix + introText.
  +0x1e8 (160,335) / +0x234 (160,360): passscore/masterscore lines from
  FUN_00409fb0(score, pass, high, total) — NOT noteText. texts[3] (sprite
  0x2cc at (580,260) 250x150) is "" in career, arcadeNoteText in arcade.
  expertbadge (208,390) / expert text (141,339) stay HIDDEN in intro.
  Note: arcade state6 never calls FUN_0040bb50(0) (only career does) —
  RESOLVED in Session 4: arcade dialog is never shown at all.

## Session 4 resolutions (disasm-verified)
- Seated guest Y RESOLVED: FUN_00457cb0 disasm — Y = chairBottom +
  chairH/2 + 9 where chair bounds are WORLD bounds from FUN_0043b4d0
  (chair vslot+0x28 bounds + parent table offset). Chair sprite anchor
  BL at rel (22+i*sp, 4), 35x30 => bottom = table.y+4 => guest Y =
  table.y+28, X = chair center (+17). Guests must be drawn AFTER tables
  (game-root children added at creation, after tables): full seated frame
  (h~60, regy~45) shows head/torso over the tablecloth edge. Verified by
  capture (draw-before-table variant showed heads-only and was rejected).
- Quinn idle ambient (FUN_0042c8e0 + game+0xdd8 in FUN_00453010): timer
  rand%2001+5000; on expiry, if logical==0: rand%5 -> 0:slot16(15),
  1:slot16(16), 2:slot16(17), 3/4:slot16(0). Quinn amb names = quinn_amb0/1/2.
- Play-once vs loop anims: sprite slot13 FUN_00462f30 sets byte+0x98=1,
  +0x9c=1 (loop); slot14 FUN_00462f60 sets +0x98=0, +0x9c=param2
  (play-once, hold last frame). FUN_00462040 finished =
  !FUN_0045e0d0(subtree-playing). Waitress slot15->slot13 (directionals
  loop), slot16->slot14 (idle0/ambient15 play-once; FUN_0042f750 gate:
  finished OR current-not-ambient-index). Quinn FIX18/HAPPY19/ambients
  via slot16 play-once; on finish FUN_0042fcb0 falls through to slot15(0)
  looping idle. Implemented via anim_loop + cycle clamp in draw.
- Planning tip (venue1/level1 only): FUN_00453870 career branch loads
  scripts/planning_tutorial.lua: MakeDialog + Bitmap introballoon at
  (kCenter-145, kCenter-70)=(255,330) 367x179, Text planning_tip at
  (370,403) w255 center 21px, Button "ok" at (370,128) ->
  PopModal + RevealPlanningButtons (options hidden until dismissed).
  Implemented as LevelIntro.tip gate in the planning stage.
- Arcade intro CONFIRMED ABSENT: FUN_00453870 arcade branch calls
  FUN_00451470 + state=2 directly; dialog never shown. Our direct-to-game
  arcade flow is behaviorally identical.
- Mood reset FUN_00439bb0: +0x188 mood timer = 0 added to mood_reset.
- Station arrival points: RESOLVED in Session 5 (exact FUN_004300f0 formulas).

## Session 5 resolutions (disasm/decompile-verified)
- Destinations (FUN_004300f0 disasm + jump table @0x430420): computed ONCE
  at dequeue from the item/guest bounds rect (x1,y1,x2,y2), integer math.
  Guest tasks: (centerX, bottom+5); phase==11 guests: guest pos itself.
  Station items by id (+0x94, slot14 setId in ctor): 1301 guest tables
  (unused as tasks), 1302 DJ (centerX, bottom+10-h/2), 1303 headtable
  (centerX, bottom+5), 1304 serving/plates (x1+serverW/2, bottom+serverH/2;
  serverW/H = current frame slot12/11), 1305 default (centerX, bottom),
  1306 drink obj (centerX, bottom+5+h/4), 1307 dishbin (x1+5, bottom+5),
  1308 wine table (x1+5, bottom+5). Alerts (1000-1003) use the default
  case on the problem-sprite rect. Cached per task at dequeue (cur_dest).
  Slot semantics: static sprites slot12=height (FUN_00488f70 frame+0x10),
  slot13=width (+0xc); anim sprites slot11=height (anim vslot10), slot12=
  width (anim vslot9); frame layout {x,y,?,w(+0xc),h(+0x10),regx(+0x14),
  regy(+0x18)} stride 0x3c (FUN_0045f100).
- Obstacle rects (FUN_004506f0 registrations into game+0x14b0 list, copied
  to the grid mgr): guest tables (x+10,y,x+w,y+h); headtable bounds with
  y1 -= (2*h)/3 => (237,-25,443,181); serving bounds shifted +20x =>
  (538,30,820,230); drink station (8, y0, 8+w, 437+h) with y0=412
  QuinnsTable (y2=553 — original adds 437 in both branches, preserved) or
  437 champagne. Dishbin/wine/music/DJ are NOT obstacles. Implemented in
  grid_blocked.
- End dialog rebuilt to FUN_0040b040/FUN_0040bb50/FUN_00409fb0: bg = level
  introBG image (same dialog object as intro; portrait Quinn_poor/normal/
  expert is a full-frame 800x600 overlay at (45,0) — double-Quinn with the
  baked bg Quinn is the original look). Only FOUR score lines exist
  (yourscore/passscore/masterscore/totalscore, 180x20 arial at x=300):
  mode1 win shows your+total, mode2 lose your+pass, mode4 expert all four
  at x=330 y=335+ plus speech resized (320,75,400x95), Flo text +0x150
  (225,220,400x100) when winTextFlo exists, expert badge (208,390) + text
  (141,339). Buttons: mode1 Continue (350,381), mode2 Restart (350,351) +
  LevelMap (350,400), mode4 Continue long (375,430, btn_*_long 130x44).
  (The previous 11-category breakdown was invented and is gone.)
- Text layout (FUN_0047d8c0): align bits — horizontal: 4=center, 8=right,
  else left; vertical: 1=middle, 2=bottom. Builder align=1 => left+middle.
  <center> tags override per line (local_2c). rich_text now honors
  per-segment center and rich_text_box adds vertical centering; intro
  main text uses (120,100,800x245) + middle-v, end-dialog speech
  (310,101,230x120) / mode4 (320,75,400x95) likewise.
- Anim delay jitter (FUN_00462790 DoAnim): global counter DAT_00580b4c
  +=5 per anim build, wraps to -10 above 10; delay = base + jitter.
  Applied to servers (at logical changes) and guests (at anim-name
  changes). Loop semantics: byte+0x98 = repeat-forever (slot13), +0x9c =
  repeat count (slot14 param2; calls use 1 = play once, hold last frame).
- .mvec fonts (FUN_004b05d0 parse): header MVC4 + u16 glyph count,
  18-byte records (u32 codepoint, u16 advance at +12 in 24576-unit design
  space, outline offsets at +14 = absolute start of each glyph's outline
  stream). Files extracted to web/assets/fonts/ and parsed at startup;
  rich_text measures with exact advances for corsiva/comic/arial
  (scale = size/24576; per-glyph normalization = 1 for Latin basics).
  REMAINING at Session 5: glyph outline rasterization — RESOLVED in
  Session 6 below. Line height uses 1.28*size (original from font
  ascent/descent fields rec+8/rec+10 via FUN_004b0360/370 globals).
- XSell RESOLVED: TMainMenu slot4 (FUN_0040e3c0) checks
  FUN_00482030("xsell/xsell.xml"); absent => clears flag 0x100 on the
  "moregames" button (rendered disabled, clicks inert). Implemented as a
  disabled MoreGames button; no TXSellWindow ever opens in this build.
- 1305: no push-site found in the binary (no item uses the default-case
  id directly; alerts 1000-1003 and Quinn fix tasks take the default
  dest formula). ChefFire/Bees dynamic alert dests use (pos.x, pos.y+40)
  fallback (effects-sprite rects not yet decoded).

## Session 7 resolutions (full-system audit pass)
- Idle-home after delivery (FUN_0042d1c0 + FUN_004307c0): waitress waits
  500ms then walks to idle_home = (tableX+15+tableW, tableY+5) east of
  the guest's table (not station home); gift-to-couple sets (420,190)
  via FUN_0042c890. Quinn still goes straight home (FUN_004300f0 head).
- Happiness lerp (FUN_00436d50): display moves ±25 every 0.75s toward
  target (snap when |delta|<=25); score adds land on target clamped
  [0,max]; mood stage from displayed ratio (0.6666/0.3333 thresholds
  verified in .rdata f32). Steam FX latch (byte+0x18d, cleared only by
  FUN_00439bb0); stage-0 kiss every 10s (FUN_004380f0, hearts sprite
  every 3rd kiss, hidden at stage 3 / after 8s); stage-2 bride jitter
  when ratio < 0.17 (FUN_00436e50 < _DAT_00535498 f32=0.17).
- Alert penalty floater at item pos exactly (FUN_00443560 args), balloon
  wobble ±2px relocating every 0.4s (FUN_00414910 accum vs
  _DAT_00532250 f64=0.4).
- Arcade: spawn interval subtract without clamp (goal-check clamps the
  speedup at 10000 min, pass doubles); upgrade gate = goals+upgrades<8
  (FUN_00440310 param+0x253 taken counter; HUD button hidden at >=8).
- Chef caps verified (FUN_00432d20): tier0 (2,2,2), tier1 dinner=3,
  tier2 app=3+dinner=3 — matches chef_caps.
- Cake/bridesmaids/speaker ticks re-verified (FUN_004026a0 cake timer/
  chance one-shot, FUN_00443160 started-emit code 3, speaker roll at
  FUN_00446490 dance with chance zeroing).

## Session 8 resolutions (accents, text scale/placement, served dishes)
- Accents: the Comic Book .mvec ships ONE identical hollow-rectangle
  .notdef outline for every cp 161..255 (verified by outline-stream
  hash grouping; Arial/Monotype carry proper composed glyphs). The
  original relayout (FUN_0047d8c0) falls back to the default font for
  glyphs the requested face lacks: implemented in ui.rs glyph
  resolution (requested -> Arial default -> webfont) for both measure
  (mvec_width) and draw (draw_mvec_word), with placeholder detection
  in the .mvec parser (assets.rs). Base+combining sequences are
  composed to precomposed Latin-1 (normalize_accents) since the faces
  have no combining marks; FUN_00479cd0 decodes UTF-8 to codepoints.
- Glyph scale: run scale from FUN_0047d690 disasm —
  (1-B)·size·4/(ascent+descent), B=0.15, A=0.05 (0x583b88/8c), in the
  engine's /128 units => effective px/design-unit = size·0.8/(ascent+
  descent) with descent = max s16(rec+10) over cp<128 (parser scan,
  flag DAT_0058fbfa=0) and ascent = |s16(rec+8 of 'W')|. Line height
  = 0.8·size for .mvec faces (ascent+descent normalized to 0.8·size).
  Replaces the old size/24576 + (ascent+descent)/24576 line height;
  advances, wraps and bubble heights now use the binary's scale.
- Bubble heights measured from the actual wrap (wrap_rich_text shared
  by rich_text_box and rich_text_height): tutorial thoughtballoon,
  couple speech bubble and Quinn note bubble size to their text
  instead of char-count estimates (which overflowed in French).
  Quinn noteText is Arial 16 (FUN_004373c0 at game+0x150c), not Comic.
- Served dishes: serving-table slot sprites and carried items now use
  the planning-chosen full/empty images (game +0x1458 strings copied
  to TItemTable +0xc0 by FUN_00451470; items created with the full
  image by FUN_00434700, transferred by FUN_00452bb0/FUN_0042dff0
  unchanged) instead of the generic AppFull/DinnerFull/CakeFull and
  item_appetizer/dinner icons — thought balloons (full, FUN_00429cc0
  param2=0 seated), menu icons (item_%d) and plates now agree.
  Planning serial+1 mapping verified (serial 0..4 -> asset 1..5).
- HUD fonts: TStatusWidget texts are Arial (goal arial15 align4 box
  120x25 at (23,5) FUN_0043aa10; score arial20 align5 box 80x20 at
  (24,48) FUN_004368f0; level arial15 align5 box 76x15 at (28,76)
  FUN_00436ab0), not Comic; goal label switches to expertgoal+high
  at PASS (FUN_0043abf0). GuestBook Welcome! baseline = sprite top
  (440+25) + Arial14 ascent.

## Session 9 resolutions (intro frame, double-seating, Quinn mood fix, bubbles, full re-audit)
- Intro/end text geometry (creation-size semantics, supersedes the
  earlier frame-interior/screen-evidence guesses): FUN_0046b4a0 resize
  changes only sprite BOUNDS (+0x14..+0x20); the text object from
  FUN_0047e120 keeps wrap width [6] and box height [7] from CREATION
  (the only writer in the binary), and slot24 setText FUN_0047e400 ->
  FUN_0047e0b0 -> relayout FUN_0047d8c0 lays out with those creation
  values (wrap break compares textobj[6]*4 vs line width; vertical
  middle uses textobj[7]). Builder creations (FUN_0040b040): speech
  +0x104 230x120 align1, Flo +0x150 250x150 align1, scores 180x20
  align1, notes +0x2cc 215x150 align5, expert text +0x498 230x150
  align5. So intro main text wraps at 230 (not the bounds 800) and
  <center> lines center at 120+115=235 inside the gold sheet (yellow
  interior measured x=89.., right edge ~383-421 by row on intro_bg/
  intro_bg02, pixel-identical images); vertical middle within 120.
  End modes 1/2 (FUN_0040bb50 tail): speech bounds 230x130 at
  (282,160) — builder-initial (310,101) was wrong — rows x=310 from
  y=130+160=290 (+20 each: 290/310/330/350), Continue btn_*_long
  (130x44) at (350, 350+20+30=400); mode2 Restart/LevelMap keep
  builder spots (350,351)/(350,400). Mode4: speech wrap stays 230
  at bounds origin (320,75), Flo wrap 250 at (225,220), rows x=330
  from y=335, expert text box (141,339) 230x150 center+middle.
- End Continue buttons: GoldLong 100x44 in ALL modes. The btn_*_long
  vector in both tail blocks of FUN_0040bb50 is built (4 pushes) but
  NEVER assigned to the +0xd0 button — disasm shows pushes then
  setPos (350,400)/(375,430) with no FUN_0040a680 call; the button
  keeps the builder buttonup/buttonrollover/buttondown images.
- Guest drag/drop (FUN_0044ae30 slot14 + FUN_00457cb0 drop): on move,
  the hovered chair is the FIRST chair (table/chair order) with mouse
  delta dx in (-11,11), dy in (-16,71) from the chair stored pos
  (anchor point cx, def.y-25), tutorial-allowed; if that chair is
  occupied (FUN_00448e30 occupant != 0) hover clears. While hovered,
  the dragged guest SNAPS to the chair (FUN_0043b4d0 bounds ->
  guest_anchor); otherwise it follows the mouse. Drop seats ONLY on
  the STORED hovered chair when it differs from the origin chair —
  no nearest-chair fallback and no release-point recompute exist in
  the binary (our earlier chair_under fallback + draw highlight
  without the occupant filter seated wrong chairs / showed the heart
  on occupied chairs while the drop rejected; a later recompute-at-
  release variant broke aiming entirely and was reverted). Port:
  snap on move, drop + heart read the stored hover that the move set
  (guest visible snapped on a chair == that chair will seat).
- Quinn walk-in-place bug: refresh_server_anim's Quinn branch had no
  walk->idle transition when the path emptied (waitresses had it),
  leaving a directional walk logical (3/6/9/12) playing forever while
  standing. FUN_0042fcb0: path empty + walking flag -> slot16(0,1).
  Also implemented the FUN_00430440 just_fixed dwell (byte +0x10c):
  set on every Quinn task arrival, movement gated while anim 18
  (quinn_fix, play-once) plays in place; on finish with empty path
  the byte clears and dest becomes home [0x3a]/[0x3b] via
  FUN_00430000 (or the already-dequeued next task). Anim 19
  (quinn_happy/FUN_0042d5c0) is only for goal celebrations and the
  hint click — NOT per-fix (removed from fix_alert/quinn_deliver).
  Quinn spawn/home (116,535) confirmed at ctor FUN_0042d380(x,y).
- Dialog portrait order: the Quinn portrait sprite (+0x84, full-frame
  800x600 at (45,0), figure bbox x470-757) draws AFTER the speech/
  score texts and before the buttons in both intro and end dialogs
  (FUN_0040bb50 mode branches show texts then portrait).
- Double-seating bug: drop_guest fell back to chair_under (no
  occupancy/restrict check) and attach_guest/seat_guest cleared the
  target slot unconditionally during swaps, letting two guests share
  a chair (queue guest onto occupied chair overwrote the occupant;
  swapped guest's detach wiped the dragged guest's slot). Fixed per
  FUN_00457cb0 order (occupant moves to the dragged guest's original
  chair first, then the dragged guest attaches), owner-guarded slot
  clearing, queue->occupied drops rejected (guest returns to queue),
  and chair_under honors the tutorial restrict-chair (FUN_0041e440).
  Verified by seat-test.mjs (second guest returns to queue).
- Quinn mood fix (FUN_00458070 slot24 case1303 + FUN_0044a8d0 tail):
  clicking the couple table while the bridezilla latch (+0x18c,
  stage 3) is set removes item 1004 and enqueues the *active* server;
  the mood reset (FUN_00439bb0) fires only when Quinn (type 1)
  arrives — a waitress gift delivery no longer resets it. Alert
  clicks (1000-1003/2000, FUN_0044b360) likewise enqueue the active
  server *(game+0xb70), not Quinn unconditionally; arrival fixes
  (+200, justFixed +0x10c) apply to whoever arrives, Quinn playing
  happy anim 19 (FUN_0042d5c0).
- Couple speech THintBox (+0x118, FUN_00437c20): thoughtballoon
  238x82 at scoreboard rel (-70,0) => abs (167,57); Arial12 text
  child rel (60,-4) size 198x42 align center+middle. Stage-entry
  speeches (FUN_00438de0): stage0 bgHappy rand30 + kiss counter
  reset, stage1 from happy bgNeutral rand20 / recovering
  bgMadToNeutral rand5, stage2 bgMad rand20 + bride_groom_sad.ogg,
  stage3 hide + bridezilla.ogg; kiss every 10s plays kissing.ogg
  (+0x150, FUN_004380f0), every 3rd shows a bgHappy speech.
  Champagne boost (FUN_00448280): patience reset + fx for guests
  outside the seated anim range not dancing; no couple speech.
- Bubbles (FUN_0042a7d0/FUN_00429680/FUN_00429ec0): seated-range =
  anim {2,4,5,6,7} (anim 3 uses the default offset); type offsets
  verified (2:+6 unseated, 5:+1/+13/+1, 7:+2 unseated, 8:+18 seated/
  +6 unseated, 9:+1 seated); patience stage0 jitter ±1px; seated
  bg at frameTL+(-10,-45) with the desire icon at its FUN_0042a7d0
  position at natural size; queue bubble by patience stage thirds
  (alert0003/warning/normal + reseat variants for desires 5/6/7);
  desire FX main sprite = stage bubble image (FUN_00429680) at the
  guest frame top-left with the icon centered inside (FUN_00443560
  child sprites), replacing the invented face+icon layout.
- Accent composition (follow-up): precomposed letters missing in the
  requested face (Comic Book placeholder) are now composed in-face
  from the base letter + spacing accent glyphs the face carries
  (` ' ^ " ~ , with bbox-centered placement), so French accents in
  Comic text render in the Comic face instead of upright Arial.
- Glyph Y scale: per-glyph normalization from FUN_004b05d0 now
  applied to outline Y (denA/denB with A=0.05/B=0.15 constants).
- Debug keys (FUN_00445f20): '1'/'2' actually add 1000/50 score
  (FUN_00443560 at (400,400)); arcade upgrade button shown only
  after the first goal at (140,550) (FUN_00440310) labeled
  upgrade_available; invented countdown timer text removed (no
  timer sprite/format exists in the binary or Lua; career ends on
  guest-schedule completion, FUN_0045ca90 tail). Remaining cosmetic
  debug differences: 'c' (FUN_004447c0 effect-sprite layer toggle)
  and 'd' (celebrate anims/sounds) are approximated; anim jitter
  counter sequence still diverges from the global DoAnim counter
  order (±10ms phase only).
- Station routing to the active server (FUN_00430950(*(game+0xb70))):
  plates/chef/wine/music/dishbin/couple clicks now enqueue Quinn when
  she is selected (arrivals: plate/chef/music/dishbin = no-op clear;
  wine = FUN_0042db40 abort; drink station waitress = FUN_00448410
  abort-clear queue, Quinn = champagne mood boost). Alert clicks
  likewise target the active server (see above).
- Celebration outro (FUN_004387e0 from FUN_00446490 all-dance tail):
  during STATE_CELEBRATE the bride/groom sprites and hintbox hide and
  bg_genericdance plays at (490,520); debug 'd' triggers the same FX.
  Debug 'c' = FUN_004447c0 bring-front of the empty TMovingParticle
  sprite (+0xac0, no visible content) — implemented as no-op.
- Full-suite re-runs deferred at user request until joint review;
  last full suite (flow11b 920 — active-server alert fix retains a
  +50 bonus Quinn previously lost to expiry — seat-test, fr-shot,
  carry, smokes, arcade, expert, menu/help/hiscore/tip) was green
  before the Session 9 follow-up edits; only cargo check re-run.
- Follow-up audit (static only): guest jitter now assigned in
  guests_update in tick order (servers FUN_00453010 then guests
  FUN_00458540) instead of at draw time; tutorial TextBox is the
  THintBox with hintbg.png 300x200 + Arial15 text child 175x118 at
  rel (68,45) (FUN_004200d0/FUN_004373c0), not stretched
  thoughtballoon/Comic, and plays tutorial_window.ogg on show
  (FUN_0041e6c0); hint click (FUN_00448b40) is the confetti-blaster
  patience boost for seated-range guests (FUN_00429820: += max/2
  clamped, anim7 excluded, full-patience seated -> anim4), not a
  help textbox; hint sprite is the boostmeter anim (8 frames
  45x90) at setPos(140,470), frame = idle/10s stages 0..5 then
  500ms flash 6/7 (FUN_0045ca90 hint block), click rect its bounds;
  debug 'c' added (FUN_004447c0 invisible TMovingParticle bring-
  front, no-op), 'd' now triggers the genericdance celebration
  (bg_genericdance at (490,520), couple sprites hidden,
  FUN_004387e0) which also applies during STATE_CELEBRATE;
  station clicks route to the active server (Quinn when selected)
  for plates/chef/couple/wine/music/dishbin (FUN_00430950 on
  *(game+0xb70)); waitress arrival at the drink station aborts her
  queue (FUN_00448410 -> FUN_0042db40), Quinn arrival there is the
  champagne mood boost.
- Celebration/dance sounds identified from ctor loads
  (FUN_004684e0 fields): per-guest dance send = guest_elated.ogg
  (+0xedc, FUN_00446490 tail, once per couple); all-dance finale =
  bride_groom_to_dancefloor (+0xef4) + crowd_cheer (+0xf0c) +
  wedding_march_sting (+0xdfc, music), end FX (FUN_00443290) only
  if score >= pass; debug 'd' plays ef4+f0c exactly (FUN_00445f20).
  Hint click sound = confetti_blaster (+0xe14, FUN_00448b40).
- More follow-ups (static): guest jitter assigned in guests_update
  (tick order servers->guests); tutorial TextBox = THintBox with
  hintbg 300x200 + Arial15 175x118 at rel (68,45) (FUN_004200d0);
  hint sprite = boostmeter anim at setPos(140,470) (anchor TL
  bounds, frame reg center) with stage frames 0..5/flash 6/7;
  hint click = confetti patience boost (FUN_00448b40 +
  FUN_00429820 += max/2 clamp, anim7 excluded, seated full ->
  anim4), also used by champagne boost; credits = Monotype16
  #6a0047 in clipped window (0,140,800,375), title Monotype50,
  version Monotype20 (credits.lua recording); in-game shop OK
  button at (700,556) BR (upgrade1.lua chooseok), returning to
  pause only when opened from pause (never in current flow:
  pause menu has no shop button per pausemenu recording).

## Session 6 resolutions (font rasterizer)
- Outline stream (FUN_004a8020 tessellation switch, cache-miss path):
  byte opcodes — 1 contour start, 2/3 dx/dy accumulators (u8, span-fill
  only), 4 move (s16 x,y), 5 line (s16 x,y), 6 quadratic (s16 cx,cy,x,y),
  7 color (u8 r,g,b -> FUN_004a65d0), 8 end (scan-convert spans into the
  job cache). Coords are ABSOLUTE design s16, y DOWN-positive from the
  baseline (screen coords: baseline + y*scale, no flip; x direct).
  Glyph outline offset = u24 at record+14 (FUN_004b0400), advance =
  u16 at record+12 * _DAT_0054db78(=1/24576) * size * glyphScale
  (FUN_004b0440/FUN_004b0530; per-glyph scale = 1 for Latin basics).
  Implemented: full .mvec parser (records+outlines, color groups) in
  assets.rs, Path2D rasterizer in ui.rs rich_text (per-glyph, exact
  advances), also routed through draw_centered_text and the end-dialog
  score lines + intro pass/master lines (arial 20px). Verified by
  capture: intro/end/help/hiscore glyphs are the true Monotype Corsiva /
  Arial / Comic Book outlines.
- Line height RESOLVED: per-font (ascent+descent) em from the parser
  fields (ascent = |s16(rec+8 of 'W')|, descent = max s16(rec+10),
  design 24576): Arial 0.930em, Monotype Corsiva 1.181em, Comic Book
  1.280em. rich_text_box uses line_em*size when metrics exist (fallback
  1.28). Constants behind the relayout accumulators identified in
  .rdata (f64): _DAT_005325e0=4.0, _DAT_005325e8=3.0, _DAT_005328a0=0.5,
  _DAT_0054b4b8=0.25, _DAT_0054db78=1/128 (scale pipeline nets to
  1/24576 effective, matching the advance scale).
  ChefFire/Bees dests use the degenerate-rect point (pos.x,pos.y)
  (effects sprites are particle emitters without raster bounds in
  FUN_00415800). All other labels (HUD, floaters, buttons, options,
  hiscore rows, metamap plaque, menu texts, GuestBook Welcome!) also
  render via .mvec outlines now; remaining fillText sites are fallbacks
  only when metrics are absent.
- ChefFire/Bees RESOLVED: FUN_00415800 creates the problem sprite via
  FUN_0043d3b0 (TDishBin-class, mode 0/4) and never sets a raster image
  on it (only balloon/highlight sprites get images); the fx particles
  come from the effectsPath emitter tick. Bounds are degenerate at the
  event pos, so the default dest formula yields (pos.x, pos.y) exactly.
- 1305: no item uses it (gap in the ID range); 1301 = guest tables
  themselves (setId in FUN_00450960) — never enqueued as tasks in
  practice; dest formula A implemented for guest tasks regardless.

## Session 10 audit (static divergence hunt, user-live bug reports)
- Dialog text geometry root cause (creation-size semantics): sprite
  resize (FUN_0046b4a0) changes only bounds; text object wrap width
  [6]/box height [7] are written ONLY at creation (FUN_0047e120) and
  setText relayout (FUN_0047e400/FUN_0047d8c0) uses those forever.
  Intro speech wraps 230 centered at 235 (not bounds 800); end modes
  1/2 speech bounds (282,160)230x130 rows x=310 y=290+20n button
  (350,400), mode4 speech (320,75) Flo (225,220) rows from y=335.
  Continue buttons are builder GoldLong 100x44 in ALL modes: the
  btn_*_long vector in both tail blocks is built but never assigned
  (disasm: pushes then setPos, no FUN_0040a680 call).
- Quinn walk-in-place: refresh_server_anim Quinn branch lacked the
  walk->idle transition (FUN_0042fcb0 path-empty slot16(0,1));
  directional walk logicals stuck forever. Fixed. just_fixed dwell
  (FUN_00430440 byte +0x10c) implemented: set on Quinn arrival,
  movement gated while anim 18 plays, then home (116,535 ctor
  FUN_0042d380) or next task. Anim 19 is goal/hint only.
- Guest drag/drop (FUN_0044ae30 + FUN_00457cb0): hover = first chair
  with dx(-11,11) dy(-16,71) from chair anchor point, occupant
  clears; guest SNAPS to hovered chair on move; drop seats ONLY on
  the STORED hovered chair != origin (no fallback, no release-point
  recompute — both were tried and regressed aiming). Heart/highlight
  read the same stored hover.
- Audit-verified conforming (no change): plate dest 1304 (slot rects
  cx+-25, cy-40..cy from FUN_00432910; dest=(x1+srvW/2,bottom+srvH/2)),
  obstacle registrations (tables+headtable+serving+drink only),
  guest spawn/course waits/patience expiry (-50/8s angry_cd),
  couple speeches ranges, celebrate dance logic, tutorial gates
  (chair_allowed local idx, pickup restrict), shuffle_queue,
  arcade goal doubling + upgrade gate, options live volumes,
  alert-click active gate, button captured-state firing.
- Fixed during audit: hands-full dequeue writes dir_code=4 (was dead
  `anim` field); TButton pressed visual requires press-capture;
  web input: pointer capture on canvas (release outside still drops)
  and pointercancel acts as release (no stuck drags).
- Server-pointer correction (supersedes Session 9 active-server
  routing): game+0xb70 is the fixed QUINN pointer (stored at ctor),
  +0xb6c is the active waitress. Alerts (FUN_0044b360), drink station
  (case 1306), bridezilla couple fix (case 1303: FUN_00430950(Quinn)
  + FUN_004154f0 START item 1004; removal only at Quinn arrival via
  FUN_00439bb0) and tissue/coffee guests go to Quinn always; normal
  stations go to the active waitress (FUN_0043e740 -> +0xb6c).
  No auto-switch exists in the binary: selecting Quinn is manual
  (sprite click FUN_00442e30, hearts FX at the couple).
- Align bits corrected (FUN_0047d8c0 LAB disasm): 1=h-center,
  2=h-right, 4=v-middle, 8=v-bottom (session 5 mapping was swapped).
  Dialog align=1 sprites: lines centered in CREATION width, stacked
  from top (first baseline = bounds_y0+ascent); align=5 (expert
  text, notes, tutorial textbox): center+middle as before.
- Chair hit rect corrected from slot14 disasm: bounds expanded
  x[-10,+10] y[-15,+70] inclusive (55x115 around the 35x30 chair),
  NOT dx(-11,11)/dy(-16,71) from the corner — aiming at the chair
  center now snaps+seats as in the original.
- More audit fixes: wine dedup exception in FUN_00430950 (id 1308
  always enqueues; back+current dedup otherwise); intro special
  image sprite +0x400 drawn at (645,395) when specialIntroImage
  resolves (FUN_00409880 conditional show); Quinn-select hearts FX
  stub (FUN_00442e30: heart effects at the couple; bride/groom
  anim17 side-effect not reproduced). Verified conforming: GuestBook
  Welcome align=0 left/top (FUN_00431510 align arg 0), tutorial
  textbox align=5, plate dest rects, spawn/course/patience.
- Recording-proven text fixes (lua-recordings): planning titles
  Monotype34/24 BLACK at y10/y65 (were 24/36 burgundy); pause title
  Monotype48 black y150; shop title Monotype30 black y120; help
  title Monotype36 black y8, headers Monotype20, body Arial14 black
  (was Comic13.5), paginate Monotype20 black y457; hiscore header
  Monotype40 black y7, gamemode Monotype30; entername Monotype30
  black y180; credits title black; menu invited #4c1736, welcome/
  copyright black with recording baselines; hiscore back (400,553).
- Metamap plaque: levelinfo_bg TL at (445,465) 225x150 (texts at
  (509,522)/(509,542) sit inside it; a center-anchor reading puts
  the second line below the card — reverted after user screenshot).
- game_over dialog implemented from recording (dialog frame,
  Monotype24 black centered text, OK (400,375) -> album venue5);
  previously skipped straight to metamap after comic3.
- End-dialog placement (user-verified against the original): speech
  and score blocks sit in the gold sheet at the LEFT (x=120/160
  like the intro), portrait drawn BEHIND the texts (added last in
  FUN_0040bb50 show order; front-insert child list draws it first).
- Input: pointer capture REMOVED (unproven invention; broke clicks
  in the reporter's browser) — replaced with a window-level
  pointerup mirror guarded by mouse_down, plus pointercancel as
  release. 1.1 start chain re-traced statically end-to-end (intro
  planner -> planning tip OK -> options -> telephone -> note bubble
  close-by-click/12s -> tutorial WantToSit seating): all paths
  verified against FUN_00409880/planning_tutorial.lua/FUN_00440110.
- Loading dialog implemented (FUN_00439190 in TGameLevel ctor):
  metamap_bg + longdialog + loadscreen_quinn anim + "loading" text
  (Monotype, align5), shown ~900ms on level start (click skips);
  exact sprite offsets are register-hidden in the decompile.
  planning_end_note card (304x288 centered (400,300), created in
  FUN_00451470) drawn at reveal behind the option buttons.
  Planning tip text: Lua x=370 is the box CENTER under kHAlignCenter
  (box 242..497 inside the balloon body 255..561 at TL (255,330)).
- Guest likes/dislikes (level data) are dead in the original too: the
  creator FUN_00457070 copies them into guest +0x1a4/+0x1b0 lists
  (FUN_00454e00/FUN_00454e80), but only the guest ctor/dtor/copy
  (FUN_0042bae0, FUN_0042c470, FUN_00432910, FUN_00433a20) touch those
  offsets. Matching uses matchType only, so the port drops both fields.
