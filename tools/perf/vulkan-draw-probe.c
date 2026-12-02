/* Linux 64-bit profiling shim. Count submitted Vulkan draw commands between presents.
 * Build privately with cc -O2 -shared -fPIC vulkan-draw-probe.c -o libvulkan.so.1 -ldl -pthread.
 * Put that directory first on LD_LIBRARY_PATH and set TBG_VK_DRAW_REPORT to a private CSV path. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

typedef void *Handle;
typedef uint32_t U;
typedef uint64_t U64;
typedef void (*Proc)(void);
typedef Proc (*GetProc)(Handle, const char *);
typedef struct { U type; const void *next; U wait_count; const void *waits, *stages; U count; const Handle *buffers; U signals; const void *signal_semaphores; } Submit;
typedef struct { U type; const void *next; Handle buffer; U mask; } BufferInfo;
typedef struct { U type; const void *next; U flags, waits; const void *wait_info; U count; const BufferInfo *buffers; U signals; const void *signal_info; } Submit2;
enum { DIRECT, INDEXED, INDIRECT, INDEXED_INDIRECT, COUNT_INDIRECT, INDEXED_COUNT_INDIRECT, KINDS };
typedef struct { U64 n[KINDS]; } Counts;
typedef struct { Handle buffer; Counts draws; } Record;

#define CAPACITY 32768
static Record records[CAPACITY];
static Counts submitted;
static U64 overflow, frame;
static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;
static pthread_once_t initialized = PTHREAD_ONCE_INIT;
static GetProc instance_proc, device_proc;
static FILE *output;
static Record *record(Handle buffer) {
    uintptr_t start = ((uintptr_t)buffer >> 4) % CAPACITY;
    for (U i=0; i<CAPACITY; ++i) {
        Record *r=&records[(start+i)%CAPACITY];
        if (!r->buffer || r->buffer==buffer) { r->buffer=buffer; return r; }
    }
    ++overflow;
    return NULL;
}
static void add(Counts *to, const Counts *from) { for(U i=0;i<KINDS;++i) to->n[i]+=from->n[i]; }
static void increment(Handle buffer,U kind) { pthread_mutex_lock(&mutex);Record *r=record(buffer);if(r)r->draws.n[kind]++;pthread_mutex_unlock(&mutex); }
static void initialize(void) {
    const char *loader=getenv("TBG_VK_SYSTEM_LOADER");
    if (!loader) loader="/lib/x86_64-linux-gnu/libvulkan.so.1";
    void *real=dlopen(loader,RTLD_NOW|RTLD_LOCAL);
    if(!real){ fputs("Vulkan draw probe could not open the system loader.\n",stderr);_exit(2); }
    instance_proc=(GetProc)dlsym(real,"vkGetInstanceProcAddr");
    device_proc=(GetProc)dlsym(real,"vkGetDeviceProcAddr");
    const char *path=getenv("TBG_VK_DRAW_REPORT");
    if (!instance_proc || !device_proc || !path || !(output=fopen(path,"w"))) _exit(2);
    fputs("frame,monotonic_ns,direct,indexed,indirect,indexed_indirect,count_indirect,indexed_count_indirect,overflow\n",output);
}
#define DECL(name,ret,args) static ret (*real_##name) args; static ret name args
DECL(vkBeginCommandBuffer,int,(Handle b,const void *info)) {
    int status=real_vkBeginCommandBuffer(b,info);
    if(!status){pthread_mutex_lock(&mutex);Record *r=record(b);if(r)memset(&r->draws,0,sizeof(r->draws));pthread_mutex_unlock(&mutex);}
    return status;
}
DECL(vkCmdDraw,void,(Handle b,U n,U instances,U first,U inst)) {increment(b,DIRECT);real_vkCmdDraw(b,n,instances,first,inst);}
DECL(vkCmdDrawIndexed,void,(Handle b,U n,U instances,U first,int32_t offset,U inst)) {increment(b,INDEXED);real_vkCmdDrawIndexed(b,n,instances,first,offset,inst);}
#define INDIRECT_FN(name,kind) DECL(name,void,(Handle cmd,Handle buffer,U64 offset,U count,U stride)){increment(cmd,kind);real_##name(cmd,buffer,offset,count,stride);}
INDIRECT_FN(vkCmdDrawIndirect,INDIRECT)
INDIRECT_FN(vkCmdDrawIndexedIndirect,INDEXED_INDIRECT)
#define COUNT_FN(name,kind) DECL(name,void,(Handle cmd,Handle buffer,U64 offset,Handle counts,U64 count_offset,U max,U stride)){increment(cmd,kind);real_##name(cmd,buffer,offset,counts,count_offset,max,stride);}
COUNT_FN(vkCmdDrawIndirectCount,COUNT_INDIRECT)
COUNT_FN(vkCmdDrawIndexedIndirectCount,INDEXED_COUNT_INDIRECT)
COUNT_FN(vkCmdDrawIndirectCountKHR,COUNT_INDIRECT)
COUNT_FN(vkCmdDrawIndexedIndirectCountKHR,INDEXED_COUNT_INDIRECT)
DECL(vkCmdExecuteCommands,void,(Handle b,U count,const Handle *commands)){
    pthread_mutex_lock(&mutex);
    Record *r=record(b);
    if(r) for(U i=0;i<count;++i){Record *s=record(commands[i]);if(s)add(&r->draws,&s->draws);}
    pthread_mutex_unlock(&mutex);real_vkCmdExecuteCommands(b,count,commands);
}
DECL(vkQueueSubmit,int,(Handle queue,U count,const Submit *info,Handle fence)){
    Counts batch={0};pthread_mutex_lock(&mutex);
    for(U i=0;i<count;++i)for(U j=0;j<info[i].count;++j){Record *r=record(info[i].buffers[j]);if(r)add(&batch,&r->draws);}
    pthread_mutex_unlock(&mutex);
    int status=real_vkQueueSubmit(queue,count,info,fence);
    if(!status){pthread_mutex_lock(&mutex);add(&submitted,&batch);pthread_mutex_unlock(&mutex);}return status;
}
#define SUBMIT2(name) DECL(name,int,(Handle queue,U count,const Submit2 *info,Handle fence)){ \
    Counts batch={0};pthread_mutex_lock(&mutex); \
    for(U i=0;i<count;++i)for(U j=0;j<info[i].count;++j){Record *r=record(info[i].buffers[j].buffer);if(r)add(&batch,&r->draws);} \
    pthread_mutex_unlock(&mutex);int status=real_##name(queue,count,info,fence); \
    if(!status){pthread_mutex_lock(&mutex);add(&submitted,&batch);pthread_mutex_unlock(&mutex);}return status; }
SUBMIT2(vkQueueSubmit2)
SUBMIT2(vkQueueSubmit2KHR)
DECL(vkQueuePresentKHR,int,(Handle queue,const void *present)){
    int status=real_vkQueuePresentKHR(queue,present);
    if(status==0 || status==1000001003){
        struct timespec now;clock_gettime(CLOCK_MONOTONIC,&now);pthread_mutex_lock(&mutex);
        fprintf(output,"%lu,%lu",++frame,(U64)now.tv_sec*1000000000u+(U64)now.tv_nsec);
        for(U i=0;i<KINDS;++i)fprintf(output,",%lu",submitted.n[i]);
        fprintf(output,",%lu\n",overflow);fflush(output);memset(&submitted,0,sizeof(submitted));pthread_mutex_unlock(&mutex);
    }
    return status;
}
Proc vkGetInstanceProcAddr(Handle,const char *);
Proc vkGetDeviceProcAddr(Handle,const char *);
static Proc replacement(const char *name,Proc actual){
    if(!actual)return NULL;
    if(!strcmp(name,"vkGetInstanceProcAddr"))return (Proc)vkGetInstanceProcAddr;
    if(!strcmp(name,"vkGetDeviceProcAddr"))return (Proc)vkGetDeviceProcAddr;
#define MAP(fn) if(!strcmp(name,#fn)){real_##fn=(__typeof__(real_##fn))actual;return (Proc)fn;}
    MAP(vkBeginCommandBuffer) MAP(vkCmdDraw) MAP(vkCmdDrawIndexed)
    MAP(vkCmdDrawIndirect) MAP(vkCmdDrawIndexedIndirect) MAP(vkCmdDrawIndirectCount) MAP(vkCmdDrawIndexedIndirectCount)
    MAP(vkCmdDrawIndirectCountKHR) MAP(vkCmdDrawIndexedIndirectCountKHR)
    MAP(vkCmdExecuteCommands) MAP(vkQueueSubmit) MAP(vkQueueSubmit2) MAP(vkQueueSubmit2KHR) MAP(vkQueuePresentKHR)
    return actual;
}
Proc vkGetInstanceProcAddr(Handle h,const char *name){pthread_once(&initialized,initialize);return replacement(name,instance_proc(h,name));}
Proc vkGetDeviceProcAddr(Handle h,const char *name){pthread_once(&initialized,initialize);return replacement(name,device_proc(h,name));}
