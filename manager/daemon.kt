package tskk.manager

import java.io.File

class TskkExtremeEngine {
    private val gameTriggers = listOf("gamescope", "steam", "wine64-preloader", "vkcube", "retroarch", "godot")
    private val codeTriggers = listOf("rustc", "cargo", "kotlinc", "clangd", "gcc", "g++", "ld", "lld", "rubyc")
    private var currentMode = "INIT"

    fun applyBaseSoftwareBeef() {
        // 1. Kernel VM, Scheduler & TCP BBR Low-Latency Network Tuning
        val sysctls = mapOf(
            "vm.swappiness" to "1",
            "vm.dirty_ratio" to "40",
            "vm.dirty_background_ratio" to "10",
            "vm.vfs_cache_pressure" to "50",
            "kernel.sched_autogroup_enabled" to "0",
            "net.core.default_qdisc" to "fq",
            "net.ipv4.tcp_congestion_control" to "bbr",
            "net.core.rmem_max" to "16777216",
            "net.core.wmem_max" to "16777216"
        )
        sysctls.forEach { (k, v) ->
            runCatching { ProcessBuilder("sysctl", "-w", "$k=$v").start().waitFor() }
        }

        // 2. Lock all CPU frequency governors to performance
        File("/sys/devices/system/cpu").listFiles()
            ?.filter { it.name.startsWith("cpu") && it.name.drop(3).all(Char::isDigit) }
            ?.forEach { cpu ->
                val gov = File(cpu, "cpufreq/scaling_governor")
                if (gov.exists()) runCatching { gov.writeText("performance") }
            }

        // 3. Force DRM/GPU power profile to high & enable global Vulkan shader cache + RAM-disk env
        File("/sys/class/drm").listFiles()?.forEach { card ->
            val dpm = File(card, "device/power_dpm_force_performance_level")
            if (dpm.exists()) runCatching { dpm.writeText("high") }
        }

        // 4. Mount 2GB DDR RAM-disk scratchpad for instant builds
        val mountDir = File("/tmp/tskkX-build")
        if (!mountDir.exists()) mountDir.mkdirs()
        val mounts = runCatching { File("/proc/mounts").readText() }.getOrDefault("")
        if (!mounts.contains("/tmp/tskkX-build")) {
            runCatching {
                ProcessBuilder("mount", "-t", "tmpfs", "-o", "size=2G,noatime", "tmpfs", "/tmp/tskkX-build")
                    .start().waitFor()
            }
        }

        // 5. Export Vulkan & Cargo RAM-disk variables system-wide
        runCatching {
            File("/etc/profile.d/tskkX-env.sh").writeText(
                """
                export CARGO_TARGET_DIR=/tmp/tskkX-build
                export RADV_PERFTEST=gpl
                export __GL_SHADER_DISK_CACHE=1
                export __GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1
                export MESA_SHADER_CACHE_MAX_SIZE=4G
                """.trimIndent() + "\n"
            )
        }
    }

    fun boostProcess(pid: String, isGame: Boolean) {
        // Pin game/compiler threads away from Core 0 (OS IRQ core) onto Cores 1..15
        runCatching { ProcessBuilder("taskset", "-apc", "1-15", pid).start() }
        runCatching { ProcessBuilder("renice", "-n", "-15", "-p", pid).start() }
        runCatching { ProcessBuilder("ionice", "-c", "1", "-n", "0", "-p", pid).start() }

        if (isGame) {
            File("/sys/bus/usb/devices").listFiles()?.forEach { dev ->
                val ctrl = File(dev, "power/control")
                if (ctrl.exists()) runCatching { ctrl.writeText("on") }
            }
        }
    }

    fun tick() {
        var detected = "EXTREME_READY"
        File("/proc").listFiles()
            ?.filter { it.isDirectory && it.name.all(Char::isDigit) }
            ?.forEach { proc ->
                val comm = runCatching { File(proc, "comm").readText().trim() }.getOrNull() ?: return@forEach
                when {
                    gameTriggers.any { comm.contains(it, ignoreCase = true) } -> {
                        detected = "EXTREME_GAMING_ACTIVE"
                        boostProcess(proc.name, isGame = true)
                    }
                    codeTriggers.any { comm.contains(it, ignoreCase = true) } -> {
                        detected = "EXTREME_CODING_ACTIVE"
                        boostProcess(proc.name, isGame = false)
                    }
                }
            }

        if (detected != currentMode) {
            currentMode = detected
            runCatching { File("/run/tskkX-status").writeText("$detected\n") }
            println("[tskkX.m] State -> $detected")
        }
    }
}

fun main() {
    val engine = TskkExtremeEngine()
    engine.applyBaseSoftwareBeef()
    while (true) {
        engine.tick()
        Thread.sleep(350)
    }
}
