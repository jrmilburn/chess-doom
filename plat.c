#include <stdio.h>
#include <stdint.h>
#include <sys/types.h>
#include <sys/stat.h>
#include "doomgeneric.h"
static long ec(long n,long a,long b,long c){register long a7 __asm__("a7")=n;register long a0 __asm__("a0")=a;register long a1 __asm__("a1")=b;register long a2 __asm__("a2")=c;__asm__ volatile("ecall":"+r"(a0):"r"(a1),"r"(a2),"r"(a7):"memory");return a0;}
static int pc(char c,FILE*f){(void)f;ec(1,c,0,0);return c;}
static FILE so=FDEV_SETUP_STREAM(pc,NULL,NULL,_FDEV_SETUP_WRITE);
FILE*const stdout=&so;FILE*const stderr=&so;FILE*const stdin=&so;
int open(const char*p,int f,...){return ec(2,(long)p,f,0);}
int close(int fd){return 0;}
ssize_t read(int fd,void*b,size_t n){return ec(3,fd,(long)b,n);}
ssize_t write(int fd,const void*b,size_t n){return n;}
off_t lseek(int fd,off_t o,int w){return ec(4,fd,(long)o,w);}
int fstat(int fd,struct stat*s){return -1;} int mkdir(const char*p,mode_t m){return -1;}
int unlink(const char*p){return -1;} int rename(const char*a,const char*b){return -1;} int system(const char*c){return -1;}
void _exit(int c){ec(5,c,0,0);for(;;);}
void DG_Init(){} void DG_SetWindowTitle(const char*t){}
extern unsigned char*I_VideoBuffer; extern struct{uint8_t b,g,r,a;}colors[256];
void DG_DrawFrame(){ec(6,(long)I_VideoBuffer,(long)colors,0);}
void DG_SleepMs(uint32_t ms){ec(7,ms,0,0);} uint32_t DG_GetTicksMs(){return ec(8,0,0,0);}
int DG_GetKey(int*p,unsigned char*k){return 0;}
int main(){char*av[]={"doom","-iwad","doom1.wad",
#ifdef DEMO
"-timedemo","demo1",0};doomgeneric_Create(5,av);
#else
"-warp","1","1",0};doomgeneric_Create(6,av);
#endif
for(;;)doomgeneric_Tick();}
