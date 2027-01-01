#include <jni.h>
#include <sys/mman.h>
#include <unistd.h>

JNIEXPORT void JNICALL Java_id_tinydroid_pages_Pages_fill(JNIEnv *env, jclass cls, jobject buffer) {
    jbyte *p = (*env)->GetDirectBufferAddress(env, buffer);
    if (p && (*env)->GetDirectBufferCapacity(env, buffer) == 525) p[524] = p[0] + 2;
}

JNIEXPORT jstring JNICALL Java_id_tinydroid_pages_Pages_probe(JNIEnv *env, jclass cls, jintArray pair) {
    if (getpagesize() != 4096) return (*env)->NewStringUTF(env, "page size");
    volatile jint *p = mmap(0, 8192, PROT_READ | PROT_WRITE, MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
    if (p == MAP_FAILED) return (*env)->NewStringUTF(env, "mmap");
    jint *a = (*env)->GetIntArrayElements(env, pair, 0);
    if (!a) { munmap((void *)p, 8192); return 0; }
    p[1024] = a[0] + a[1];
    int failed = mprotect((char *)p + 4096, 4096, PROT_READ);
    p[0] = p[1024];
    a[0] = p[0];
    (*env)->ReleaseIntArrayElements(env, pair, a, 0);
    if (munmap((void *)p, 8192)) return (*env)->NewStringUTF(env, "munmap");
    return (*env)->NewStringUTF(env, failed ? "mprotect" : "Android 11 JNI");
}
