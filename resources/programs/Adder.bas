10 rem adder: eat, grow, and don't bite yourself. written for mac64
20 rem w, a, s and d to turn, or a joystick in port 2
100 sc=1024:cc=55296:hi=0:dim q%(999)
110 v=54296:s=54272:pokes+5,9:pokes+6,0:pokes+24,15
200 rem a new game
210 poke53280,5:poke53281,0:print"{clr}{lgrn}  adder        score 0       best"hi
220 fori=0to39:pokesc+40+i,160:pokecc+40+i,5:pokesc+960+i,160:pokecc+960+i,5:next
230 fori=2to23:pokesc+i*40,160:pokecc+i*40,5:pokesc+i*40+39,160:pokecc+i*40+39,5:next
240 h=0:t=0:n=0:g=4:d=1:p=500:q%(0)=p:pokecc+p,13:pokesc+p,81:gosub600
250 print"{home}{down}{down}{down}{down}{down}{down}"tab(8)"{white}press a key, or fire"
260 geta$:if a$="" and (peek(56320)and16) then 260
270 print"{up}"tab(8)"                    "
300 rem once round for each step
310 j=peek(56320):geta$
320 if (a$="w" or (j and 1)=0) and d<>40 then d=-40:goto 360
330 if (a$="s" or (j and 2)=0) and d<>-40 then d=40:goto 360
340 if (a$="a" or (j and 4)=0) and d<>1 then d=-1:goto 360
350 if (a$="d" or (j and 8)=0) and d<>-1 then d=1
360 p=p+d:c=peek(sc+p):if c<>32 and c<>90 then 500
370 h=h+1:if h>999 then h=0
380 q%(h)=p:pokecc+p,13:pokesc+p,81
390 if c=90 then n=n+10:g=g+3:gosub600:pokes+4,32:pokes+1,40:pokes+4,33:print"{home}"tab(20)n
400 if g>0 then g=g-1:goto 310
410 pokesc+q%(t),32:t=t+1:if t>999 then t=0
420 goto 310
500 rem bitten
510 pokes+4,128:pokes+1,6:pokes+4,129:poke53280,2
520 if n>hi then hi=n
530 print"{home}{down}{down}{down}{down}{down}{down}"tab(11)"{red} ouch! you got"n"{left} "
540 fori=1to1500:next:geta$:pokes+4,128
550 goto 200
600 rem something to eat, somewhere empty
610 f=int(rnd(1)*880)+80:if peek(sc+f)<>32 then 610
620 pokecc+f,2+int(rnd(1)*6):pokesc+f,90:return
