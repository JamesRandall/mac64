10 rem invention: j s bach's two-part invention in c, the first part of it. for mac64
20 rem each hand has a voice of the sid, and the notes are drawn as they're played
100 s=54272:fori=0to24:pokes+i,0:next
110 pokes+5,10:pokes+6,40:pokes+3,4:pokes+12,10:pokes+13,56:pokes+10,2:pokes+24,15
120 dim l%(83),h%(83):f=278.7:fori=0to83
130 k=int(f):h%(i)=int(k/256):l%(i)=k-256*h%(i):f=f*2^(1/12):next
140 poke53280,11:poke53281,0:print"{clr}{yellow}  invention no. 1{white}  johann sebastian bach"
200 rem the tune: two numbers for each sixteenth, -1 to hold and 0 to rest
210 x=0:sc=1024:cc=55296:t=ti
220 reada,b:ifa=-2then400
230 ifa>0thenpokes+4,64:pokes,l%(a):pokes+1,h%(a):pokes+4,65:p=a:c=7
240 ifb>0thenpokes+11,64:pokes+7,l%(b):pokes+8,h%(b):pokes+11,65:q=b:d=14
250 ifa=0thenpokes+4,64:p=0
260 ifb=0thenpokes+11,64:q=0
270 ifp>0theny=24-int((p-24)/2.1):pokecc+y*40+x,c:pokesc+y*40+x,81:c=8
280 ifq>0theny=24-int((q-24)/2.1):pokecc+y*40+x,d:pokesc+y*40+x,81:d=6
290 x=x+1:ifx=40thenx=0:gosub500
300 ifti-t<9then300
310 t=t+9:goto220
400 fori=1to2000:next:pokes+4,64:pokes+11,64
410 fori=1to1500:next:restore:gosub500:goto200
500 rem a clean sheet
510 print"{clr}{yellow}  invention no. 1{white}  johann sebastian bach":return
1000 data0,0,48,-1,50,-1,52,-1,53,-1,50,-1,52,-1,48,-1
1010 data55,0,-1,36,60,38,-1,40,59,41,-1,38,60,40,-1,36
1020 data62,43,55,-1,57,31,59,-1,60,0,57,-1,59,-1,55,-1
1030 data62,0,-1,43,67,45,-1,47,65,48,-1,45,67,47,-1,43
1040 data64,48,69,-1,67,47,65,-1,64,48,67,-1,65,50,69,-1
1050 data67,52,65,-1,64,43,62,-1,60,45,64,-1,62,47,65,-1
1060 data64,48,62,-1,60,40,59,-1,57,42,60,-1,59,43,62,-1
1070 data60,45,59,-1,57,47,55,-1,54,48,57,-1,55,-1,59,-1
1080 data57,38,-1,-1,50,42,-1,-1,60,45,-1,-1,-1,38,62,-1
1090 data59,43,57,-1,55,35,54,-1,52,36,55,-1,54,38,57,-1
1100 data55,40,59,-1,57,42,60,-1,59,43,62,-1,60,40,64,-1
1110 data62,35,59,-1,60,-1,62,36,67,38,-1,-1,59,26,-1,-1
1120 data55,31,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1
1130 data-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1
1140 data-2,0
