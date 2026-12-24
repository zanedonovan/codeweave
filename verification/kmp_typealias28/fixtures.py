"""Fixed authored source-set controls for an ordinary local actual typealias."""
COMMON="src/commonMain/kotlin/demo/Lock.kt"
CALLER="src/commonMain/kotlin/app/Caller.kt"
ALIAS="src/jvmMain/kotlin/demo/Lock.kt"
PROVIDER="src/jvmMain/kotlin/demo/LocalLock.kt"
IMPL="src/jvmMain/kotlin/demo/impl/LocalLock.kt"
EXPECT="package demo\n\nexpect class Lock {\n    fun acquire()\n}\n"
USE="package app\n\nimport demo.Lock\n\nfun forward(lock: Lock) {\n    lock.acquire()\n}\n"
LOCAL="package demo\n\nclass LocalLock {\n    fun acquire() {}\n}\n"
SAME="package demo\n\nactual typealias Lock = LocalLock\n"
BASE={COMMON:EXPECT,CALLER:USE,ALIAS:SAME,PROVIDER:LOCAL}
QUALIFIED={COMMON:EXPECT,CALLER:USE,ALIAS:SAME.replace("= LocalLock","= demo.impl.LocalLock"),IMPL:LOCAL.replace("package demo","package demo.impl")}
IMPORTED={**QUALIFIED,ALIAS:"package demo\n\nimport demo.impl.LocalLock\n\nactual typealias Lock = LocalLock\n"}
EXPLICIT_PUBLIC={**BASE,PROVIDER:LOCAL.replace("class LocalLock","public class LocalLock").replace("fun acquire()","public fun acquire()")}
EXTRA={**BASE,PROVIDER:LOCAL.replace("fun acquire() {}","fun acquire() {}\n    fun release() {}")}
# Original literal external alias remains compiler-invalid; no external classpath guesses.
def variants():
 return {
 "same-package":(BASE,True,"demo.LocalLock"),
 "qualified":(QUALIFIED,True,"demo.impl.LocalLock"),
 "imported":(IMPORTED,True,"demo.impl.LocalLock"),
 "ordinary-public":(EXPLICIT_PUBLIC,True,"demo.LocalLock"),
 "extra-member":(EXTRA,True,"demo.LocalLock"),
 "wrong-member":({**BASE,PROVIDER:LOCAL.replace("acquire()","release()")},False,None),
 "private":({**BASE,PROVIDER:LOCAL.replace("fun acquire()","private fun acquire()")},False,None),
 "arity":({**BASE,PROVIDER:LOCAL.replace("acquire()","acquire(n: Int)")},False,None),
 "return":({**BASE,PROVIDER:LOCAL.replace("acquire() {}","acquire(): Int = 1")},False,None),
 "duplicate":({**BASE,"src/jvmMain/kotlin/demo/Duplicate.kt":LOCAL},False,None),
 "duplicate-escaped":({**BASE,"src/jvmMain/kotlin/demo/Backtick.kt":LOCAL.replace("class LocalLock","class `LocalLock`")},False,None),
 "duplicate-escaped-package":({**BASE,"src/jvmMain/kotlin/demo/BacktickPackage.kt":LOCAL.replace("package demo","package `demo`")},False,None),
 "import-competitor":({**IMPORTED,PROVIDER:LOCAL},True,"demo.impl.LocalLock"),
 }
