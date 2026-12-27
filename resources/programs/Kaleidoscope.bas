10 rem kaleidoscope: the same eight ways round, and never the same twice. for mac64
20 rem any key for a new one
100 sc=1024:cc=55296:dim r(24):fori=0to24:r(i)=i*40:next
110 dim s(7):fori=0to7:reads(i):next
120 data 160,81,87,90,102,91,83,32
200 poke53280,0:poke53281,0:print"{clr}":x=rnd(-ti)
210 a=int(rnd(1)*13):b=int(rnd(1)*13):dx=1:dy=1
220 k=1+int(rnd(1)*15):c=s(int(rnd(1)*8)):n=4+int(rnd(1)*16)
300 rem wander, and draw it eight times
310 fori=1ton
320 a=a+dx:ifa<0ora>12thendx=-dx:a=a+2*dx
330 b=b+dy:ifb<0orb>12thendy=-dy:b=b+2*dy
340 ifrnd(1)<.3thendx=int(rnd(1)*3)-1
350 ifrnd(1)<.3thendy=int(rnd(1)*3)-1
360 p=r(12-a)+20:q=r(12+a)+20:u=r(12-b)+20:v=r(12+b)+20
370 pokecc+p-b,k:pokesc+p-b,c:pokecc+p+b,k:pokesc+p+b,c
380 pokecc+q-b,k:pokesc+q-b,c:pokecc+q+b,k:pokesc+q+b,c
390 pokecc+u-a,k:pokesc+u-a,c:pokecc+u+a,k:pokesc+u+a,c
400 pokecc+v-a,k:pokesc+v-a,c:pokecc+v+a,k:pokesc+v+a,c
410 geta$:ifa$<>""then200
420 next:goto210
