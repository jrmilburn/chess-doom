use shakmaty::{Chess,Position,uci::UciMove};
use std::{env,fs,time::Instant};
struct G{m:[UciMove;9],n:u64,ones:u64}
impl G{
 fn new()->G{let f=|s:&str|s.parse::<UciMove>().unwrap();G{m:[f("e2e4"),f("h7h6"),f("g1f3"),f("g1e2"),f("h6h5"),f("d2d4"),f("d2d3"),f("h5h4"),f("f1a6")],n:0,ones:0}}
 // one full legal game from the starting position per gate. output = "is Ba6 legal?"
 #[inline] fn nor(&mut self,a:bool,b:bool)->bool{
  self.n+=1;let mut p=Chess::default();
  for i in [0,1,if a{3}else{2},4,if b{6}else{5},7]{let m=self.m[i].to_move(&p).expect("illegal setup move");p.play_unchecked(m);}
  match self.m[8].to_move(&p){Ok(m)=>{p.play_unchecked(m);self.ones+=1;true}Err(_)=>false}}
 fn not(&mut self,a:bool)->bool{self.nor(a,a)}
 fn addc(&mut self,a:u32,b:u32,mut c:bool)->(u32,bool){let mut o=0;for i in 0..32{let(x,y)=(a>>i&1!=0,b>>i&1!=0);
  let n1=self.nor(x,y);let n2=self.nor(x,n1);let n3=self.nor(y,n1);let w=self.nor(n2,n3);let p=self.nor(w,c);let q=self.nor(w,p);let r=self.nor(c,p);let s=self.nor(q,r);c=self.nor(n1,p);o|=(s as u32)<<i;}(o,c)}
 fn inv(&mut self,a:u32)->u32{let mut o=0;for i in 0..32{o|=(self.not(a>>i&1!=0) as u32)<<i}o}
 fn add(&mut self,a:u32,b:u32)->u32{self.addc(a,b,false).0}
 fn subc(&mut self,a:u32,b:u32)->(u32,bool){let nb=self.inv(b);self.addc(a,nb,true)}
 fn ltu(&mut self,a:u32,b:u32)->bool{let mut c=true;for i in 0..32{let x=a>>i&1!=0;let y=self.not(b>>i&1!=0);let n1=self.nor(x,y);let n2=self.nor(x,n1);let n3=self.nor(y,n1);let w=self.nor(n2,n3);let p=self.nor(w,c);c=self.nor(n1,p);}self.not(c)}
 fn flip(&mut self,a:u32)->u32{(a&0x7fffffff)|((self.not(a>>31!=0) as u32)<<31)}
 fn lt(&mut self,a:u32,b:u32)->bool{let x=self.flip(a);let y=self.flip(b);self.ltu(x,y)}
 fn and(&mut self,a:u32,b:u32)->u32{let mut o=0;for i in 0..32{let x=self.not(a>>i&1!=0);let y=self.not(b>>i&1!=0);o|=(self.nor(x,y) as u32)<<i}o}
 fn or(&mut self,a:u32,b:u32)->u32{let mut o=0;for i in 0..32{let x=self.nor(a>>i&1!=0,b>>i&1!=0);o|=(self.not(x) as u32)<<i}o}
 fn xor(&mut self,a:u32,b:u32)->u32{let mut o=0;for i in 0..32{let(x,y)=(a>>i&1!=0,b>>i&1!=0);let n1=self.nor(x,y);let n2=self.nor(x,n1);let n3=self.nor(y,n1);let w=self.nor(n2,n3);o|=(self.not(w) as u32)<<i}o}
 fn eq(&mut self,a:u32,b:u32)->bool{let x=self.xor(a,b);let mut v:Vec<bool>=(0..32).map(|i|x>>i&1!=0).collect();while v.len()>1{v=v.chunks(2).map(|c|{let t=self.nor(c[0],c[1]);self.not(t)}).collect()}self.not(v[0])}
 fn mux(&mut self,s:bool,a:u32,b:u32)->u32{let ns=self.not(s);let mut o=0;for i in 0..32{let p=self.nor(a>>i&1!=0,ns);let q=self.nor(b>>i&1!=0,s);o|=(self.nor(p,q) as u32)<<i}o}
 fn sh(&mut self,mut a:u32,s:u32,k:u8)->u32{for i in 0..5{let t=match k{0=>a<<(1<<i),1=>a>>(1<<i),_=>((a as i32)>>(1<<i)) as u32};a=self.mux(s>>i&1!=0,t,a)}a}
 fn mulu(&mut self,a:u32,b:u32)->u64{let(mut hi,mut lo)=(0u32,b);for _ in 0..32{let mut c=false;if lo&1!=0{let r=self.addc(hi,a,false);hi=r.0;c=r.1}lo=lo>>1|hi<<31;hi=hi>>1|(c as u32)<<31}(hi as u64)<<32|lo as u64}
 fn divu(&mut self,a:u32,b:u32)->(u32,u32){let(mut r,mut q)=(0u32,0u32);for i in(0..32).rev(){let top=r>>31!=0;r=r<<1|(a>>i&1);let(d,c)=self.subc(r,b);if c||top{r=d;q|=1<<i}}(q,r)}
 fn neg(&mut self,a:u32)->u32{self.subc(0,a).0}
}
fn native(k:u8,a:u32,b:u32)->u32{let(sa,sb)=(a as i32,b as i32);match k{
 0=>a.wrapping_add(b),1=>a.wrapping_sub(b),2=>a<<(b&31),3=>(sa<sb)as u32,4=>(a<b)as u32,5=>a^b,6=>a>>(b&31),7=>(sa>>(b&31))as u32,8=>a|b,9=>a&b,
 10=>a.wrapping_mul(b),11=>((sa as i64*sb as i64)>>32)as u32,12=>((sa as i64*b as i64)>>32)as u32,13=>((a as u64*b as u64)>>32)as u32,
 14=>if b==0{!0}else{sa.wrapping_div(sb)as u32},15=>if b==0{!0}else{a/b},16=>if b==0{a}else{sa.wrapping_rem(sb)as u32},17=>if b==0{a}else{a%b},18=>(a==b)as u32,_=>0}}
fn chess(g:&mut G,k:u8,a:u32,b:u32)->u32{match k{0=>g.add(a,b),1=>g.subc(a,b).0,2=>g.sh(a,b,0),3=>g.lt(a,b)as u32,4=>g.ltu(a,b)as u32,5=>g.xor(a,b),6=>g.sh(a,b,1),7=>g.sh(a,b,2),8=>g.or(a,b),9=>g.and(a,b),
 10=>g.mulu(a,b)as u32,13=>(g.mulu(a,b)>>32)as u32,
 11|12=>{let mut h=(g.mulu(a,b)>>32)as u32;if a>>31!=0{h=g.subc(h,b).0}if k==11&&b>>31!=0{h=g.subc(h,a).0}h}
 15|17=>{if b==0{return native(k,a,b)}let(q,r)=g.divu(a,b);if k==15{q}else{r}}
 14|16=>{if b==0{return native(k,a,b)}let(na,nb)=(a>>31!=0,b>>31!=0);let x=if na{g.neg(a)}else{a};let y=if nb{g.neg(b)}else{b};let(q,r)=g.divu(x,y);if k==14{if na!=nb{g.neg(q)}else{q}}else if na{g.neg(r)}else{r}}
 _=>g.eq(a,b)as u32}}
fn main(){
 let a:Vec<String>=env::args().collect();let mut g=G::new();
 if a[1]=="test"{let mut s=12345u32;let mut r=||{s^=s<<13;s^=s>>17;s^=s<<5;s};let e=[0,1,!0,0x80000000,0x7fffffff,2,31];let mut c=0;for k in 0..19u8{let mut n0=g.n;let mut t=0;for i in 0..149{let(x,y)=if i<49{(e[i/7],e[i%7])}else{(r(),r()>>(i%5*7))};assert_eq!(native(k,x,y),chess(&mut g,k,x,y),"op{k} {x:x} {y:x}");c+=1;t+=1}n0=g.n-n0;println!("op {k}: ok, avg {} games",n0/t)}println!("{c} checks passed");return}
 let elf=fs::read(&a[1]).unwrap();let wad=fs::read(env::var("WAD").unwrap_or("doom1.wad".into())).expect("put doom1.wad (shareware v1.9) in this folder or set WAD=/path/to/it");
 let from:u64=a[2].parse().unwrap();let cnt:u64=a[3].parse().unwrap();let usechess=a[4]=="chess";let out=&a[5];
 const B:u32=0x80000000;let mut m=vec![0u8;0x3500000];
 let w=|o:usize|u32::from_le_bytes(elf[o..o+4].try_into().unwrap());let h=|o:usize|u16::from_le_bytes(elf[o..o+2].try_into().unwrap())as usize;
 let ph=w(28)as usize;for i in 0..h(44){let p=ph+i*h(42);if w(p)==1{let(o,pa,fs)=(w(p+4)as usize,w(p+12),w(p+16)as usize);if fs>0{let d=(pa-B)as usize;m[d..d+fs].copy_from_slice(&elf[o..o+fs])}}}
 let mut x=[0u32;32];let mut pc=w(24);let(mut frame,mut pos,mut ms,mut ic)=(0u64,0usize,0u32,0u64);let mut on=false;let mut t0=Instant::now();let mut ic0=0;let mut hist=[0u64;19];let mut per=vec![];let mut last=0;
 macro_rules! alu{($k:expr,$a:expr,$b:expr)=>{{let(k,p,q)=($k as u8,$a,$b);if on{hist[k as usize]+=1;if usechess{chess(&mut g,k,p,q)}else{native(k,p,q)}}else{native(k,p,q)}}}}
 loop{
  let i=(pc.wrapping_sub(B))as usize;let ins=u32::from_le_bytes(m[i..i+4].try_into().unwrap());ic+=1;
  let rd=(ins>>7&31)as usize;let r1=x[(ins>>15&31)as usize];let r2=x[(ins>>20&31)as usize];let f3=ins>>12&7;let f7=ins>>25;let ii=((ins as i32)>>20)as u32;let mut np=pc.wrapping_add(4);let mut wr=None;
  match ins&127{
   0x37=>wr=Some(ins&0xfffff000),0x17=>wr=Some(alu!(0,pc,ins&0xfffff000)),
   0x6f=>{let o=(((ins as i32)>>31)as u32)<<20|(ins&0xff000)|(ins>>20&1)<<11|(ins>>21&0x3ff)<<1;wr=Some(np);np=alu!(0,pc,o)}
   0x67=>{let t=alu!(0,r1,ii)&!1;wr=Some(np);np=t}
   0x63=>{let o=(((ins as i32)>>31)as u32)<<12|(ins>>7&1)<<11|(ins>>25&63)<<5|(ins>>8&15)<<1;let k=match f3{0|1=>18,4|5=>3,_=>4};let c=alu!(k,r1,r2)!=0;if c!=(f3&1!=0){np=alu!(0,pc,o)}}
   0x03=>{let p=alu!(0,r1,ii).wrapping_sub(B)as usize;if p+4>m.len(){panic!("load {:x} pc {:x}",p,pc)}wr=Some(match f3{0=>m[p]as i8 as u32,1=>i16::from_le_bytes([m[p],m[p+1]])as u32,2=>u32::from_le_bytes(m[p..p+4].try_into().unwrap()),4=>m[p]as u32,_=>u16::from_le_bytes([m[p],m[p+1]])as u32})}
   0x23=>{let o=(((ins as i32)>>25)as u32)<<5|(rd as u32);let p=alu!(0,r1,o).wrapping_sub(B)as usize;if p+4>m.len(){panic!("store {:x} pc {:x}",p,pc)}let b=r2.to_le_bytes();let n=1<<f3;m[p..p+n].copy_from_slice(&b[..n])}
   0x13=>{let k=match f3{0=>0,1=>2,2=>3,3=>4,4=>5,5=>if f7&32!=0{7}else{6},6=>8,_=>9};wr=Some(alu!(k,r1,if f3==1||f3==5{ii&31}else{ii}))}
   0x33=>{let k=if f7==1{10+f3}else{match f3{0=>if f7&32!=0{1}else{0},1=>2,2=>3,3=>4,4=>5,5=>if f7&32!=0{7}else{6},6=>8,_=>9}};wr=Some(alu!(k,r1,r2))}
   0x73 if f3==0=>{let(p,q,r)=(x[10],x[11],x[12]);x[10]=match x[17]{
     1=>{if env::var("V").is_ok(){print!("{}",p as u8 as char)}0}
     2=>{let s=(p-B)as usize;let e=(s..).find(|&i|m[i]==0).unwrap();if m[s..e].ends_with(b"doom1.wad")&&q&3==0{pos=0;3}else{!0}}
     3=>{let n=(r as usize).min(wad.len()-pos);let d=(q-B)as usize;m[d..d+n].copy_from_slice(&wad[pos..pos+n]);pos+=n;n as u32}
     4=>{pos=match r{0=>q as usize,1=>(pos as i64+q as i32 as i64)as usize,_=>(wad.len()as i64+q as i32 as i64)as usize};pos as u32}
     5=>{println!("exit {p} frames {frame} instr {ic}");break}
     6=>{per.push(ic-last);last=ic;frame+=1;ms+=1;
       if frame==from{on=true;t0=Instant::now();ic0=ic;}
       if frame==from+cnt{let v=(p-B)as usize;let c=(q-B)as usize;let mut o=b"P6 320 200 255\n".to_vec();for i in 0..64000{let e=c+4*m[v+i]as usize;o.extend([m[e+2],m[e+1],m[e]])}fs::write(out,o).unwrap();
         println!("frames {} instr/frame {} seconds {:.1} games {} ones {} ops {:?}",cnt,(ic-ic0)/cnt,t0.elapsed().as_secs_f64(),g.n,g.ones,hist);println!("boot-to-first-frame instr {} recent {:?}",per[0],&per[per.len().saturating_sub(5)..]);break}0}
     7=>{ms+=p.max(1);0} 8=>ms,_=>0}}
   0x73=>wr=Some(0),0x0f=>{},_=>panic!("bad ins {:x} at {:x}",ins,pc)}
  if let Some(v)=wr{if rd!=0{x[rd]=v}}pc=np}
}
