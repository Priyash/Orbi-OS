#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/sched.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

extern char **environ;
static volatile sig_atomic_t stop_requested = 0;
static void on_signal(int sig) { (void)sig; stop_requested = 1; }
static int pidfd_signal(int pidfd, int sig) {
    return (int)syscall(SYS_pidfd_send_signal, pidfd, sig, NULL, 0);
}
static void report_errno(int fd, int value) {
    const char *p=(const char *)&value; size_t left=sizeof(value);
    while(left){ ssize_t n=write(fd,p,left); if(n<0&&errno==EINTR)continue; if(n<=0)break; p+=n; left-=(size_t)n; }
}
int main(int argc, char **argv) {
    int cgroup_fd=-1, timeout_ms=0, sep=-1;
    for(int i=1;i<argc;i++){
        if(!strcmp(argv[i],"--cgroup-fd")&&i+1<argc){ cgroup_fd=atoi(argv[++i]); }
        else if(!strcmp(argv[i],"--timeout-ms")&&i+1<argc){ timeout_ms=atoi(argv[++i]); }
        else if(!strcmp(argv[i],"--")){ sep=i+1; break; }
        else { fprintf(stderr,"invalid launcher arguments\n"); return 64; }
    }
    if(cgroup_fd<0||sep<0||sep>=argc||argv[sep][0]!='/'||timeout_ms<1||timeout_ms>3600000){
        fprintf(stderr,"absolute executable, cgroup fd and bounded timeout required\n"); return 64;
    }
    struct sigaction sa={0}; sa.sa_handler=on_signal; sigemptyset(&sa.sa_mask);
    sigaction(SIGTERM,&sa,NULL); sigaction(SIGINT,&sa,NULL); sigaction(SIGHUP,&sa,NULL);
    int error_pipe[2]; if(pipe2(error_pipe,O_CLOEXEC)<0){perror("pipe2");return 70;}
    int pidfd=-1; struct clone_args args={0};
    args.flags=CLONE_INTO_CGROUP|CLONE_PIDFD;
    args.pidfd=(uint64_t)(uintptr_t)&pidfd;
    args.cgroup=(uint64_t)cgroup_fd;
    args.exit_signal=SIGCHLD;
    pid_t child=(pid_t)syscall(SYS_clone3,&args,sizeof(args));
    if(child<0){ perror("clone3(CLONE_INTO_CGROUP|CLONE_PIDFD)"); close(error_pipe[0]);close(error_pipe[1]);return 70; }
    if(child==0){
        close(error_pipe[0]);
        if(prctl(PR_SET_PDEATHSIG,SIGKILL)<0){report_errno(error_pipe[1],errno);_exit(126);}
        if(prctl(PR_SET_NO_NEW_PRIVS,1,0,0,0)<0){report_errno(error_pipe[1],errno);_exit(126);}
        execve(argv[sep],&argv[sep],environ);
        report_errno(error_pipe[1],errno);_exit(127);
    }
    close(error_pipe[1]);
    int exec_error=0; ssize_t got;
    do { got=read(error_pipe[0],&exec_error,sizeof(exec_error)); } while(got<0&&errno==EINTR);
    close(error_pipe[0]);
    if(got>0){ int status; waitpid(child,&status,0); errno=exec_error; perror("worker execve"); close(pidfd); return 127; }
    if(got<0){ perror("exec status pipe"); pidfd_signal(pidfd,SIGKILL); waitpid(child,NULL,0); close(pidfd); return 70; }
    struct pollfd pfd={.fd=pidfd,.events=POLLIN|POLLHUP|POLLERR};
    int elapsed=0, timed_out=0;
    while(1){
        int rc=poll(&pfd,1,100);
        if(rc>0)break;
        if(rc<0&&errno!=EINTR){perror("poll pidfd");pidfd_signal(pidfd,SIGKILL);waitpid(child,NULL,0);close(pidfd);return 70;}
        elapsed+=100;
        if(stop_requested||elapsed>=timeout_ms){ timed_out=!stop_requested; pidfd_signal(pidfd,SIGTERM);
            int grace=0; while(grace<2000){ int r=poll(&pfd,1,100); if(r>0)break; grace+=100; }
            if(!(pfd.revents&(POLLIN|POLLHUP|POLLERR))) pidfd_signal(pidfd,SIGKILL);
            break;
        }
    }
    int status=0; while(waitpid(child,&status,0)<0){if(errno==EINTR)continue;perror("waitpid");close(pidfd);return 70;}
    close(pidfd);
    if(timed_out)return 124;
    if(WIFEXITED(status))return WEXITSTATUS(status);
    if(WIFSIGNALED(status))return 128+WTERMSIG(status);
    return 70;
}
