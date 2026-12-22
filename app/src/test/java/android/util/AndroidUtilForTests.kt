package android.util

import java.io.File
import java.io.FileOutputStream

// Plain stand-ins for two Android classes Trading.kt uses, so its real code runs in JVM unit tests (android.jar's own
// throw "not mocked"). Same behaviour where it matters: a write replaces the file only when it is finished.

class AtomicFile(val baseFile: File) {
    private val tmp = File(baseFile.path + ".new")
    fun readFully(): ByteArray = baseFile.readBytes()
    fun startWrite(): FileOutputStream { baseFile.parentFile?.mkdirs(); return FileOutputStream(tmp) }
    fun finishWrite(out: FileOutputStream) { out.close(); check(tmp.renameTo(baseFile) || (baseFile.delete() && tmp.renameTo(baseFile))) }
    fun failWrite(out: FileOutputStream) { out.close(); tmp.delete() }
    fun openRead(): java.io.FileInputStream = baseFile.inputStream()
    fun delete() { baseFile.delete(); tmp.delete() }
}

object Log {
    @JvmStatic fun v(tag: String?, msg: String?): Int = 0
    @JvmStatic fun d(tag: String?, msg: String?): Int = 0
    @JvmStatic fun d(tag: String?, msg: String?, t: Throwable?): Int = 0
    @JvmStatic fun i(tag: String?, msg: String?): Int = 0
    @JvmStatic fun i(tag: String?, msg: String?, t: Throwable?): Int = 0
    @JvmStatic fun w(tag: String?, msg: String?): Int = 0
    @JvmStatic fun w(tag: String?, t: Throwable?): Int = 0
    @JvmStatic fun w(tag: String?, msg: String?, t: Throwable?): Int = 0
    @JvmStatic fun e(tag: String?, msg: String?): Int = 0
    @JvmStatic fun e(tag: String?, msg: String?, t: Throwable?): Int = 0
}
