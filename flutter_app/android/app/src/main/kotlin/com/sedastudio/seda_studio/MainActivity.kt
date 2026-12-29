package com.sedastudio.seda_studio

import android.os.Bundle
import com.sedastudio.app.SedaNative
import io.flutter.embedding.android.FlutterActivity
import java.io.File
import java.io.FileOutputStream
import kotlin.concurrent.thread

class MainActivity : FlutterActivity() {
    private val assetStamp = "v2-flutter-neural-diar"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        bootRustEngine()
    }

    private fun bootRustEngine() {
        thread(name = "seda-rust-boot") {
            try {
                val baseDir = filesDir
                val modelsDir = File(baseDir, "models")
                val dataDir = File(baseDir, "data")
                val webDir = File(baseDir, "web")
                val demoFile = File(baseDir, "demo_meeting.wav")
                val stampFile = File(baseDir, ".asset_stamp")

                val currentStamp = if (stampFile.exists()) stampFile.readText().trim() else ""
                if (currentStamp != assetStamp ||
                    !File(modelsDir, "en-fa.tzf").exists() ||
                    !File(modelsDir, "speaker_embedding.onnx").exists()
                ) {
                    copyAssetDir("models", modelsDir)
                    copySingleAsset("demo_meeting.wav", demoFile)
                    stampFile.writeText(assetStamp)
                }

                dataDir.mkdirs()
                webDir.mkdirs()

                SedaNative.startServer(
                    8765,
                    dataDir.absolutePath,
                    webDir.absolutePath,
                    modelsDir.absolutePath,
                    if (demoFile.exists()) demoFile.absolutePath else "",
                )
            } catch (e: Exception) {
                android.util.Log.e("SedaStudio", "Failed booting native Rust engine", e)
            }
        }
    }

    private fun copyAssetDir(assetPath: String, destDir: File) {
        val entries = assets.list(assetPath) ?: return
        destDir.mkdirs()
        for (name in entries) {
            val childAsset = "$assetPath/$name"
            val childDest = File(destDir, name)
            val subEntries = assets.list(childAsset)
            if (subEntries != null && subEntries.isNotEmpty()) {
                copyAssetDir(childAsset, childDest)
            } else {
                copySingleAsset(childAsset, childDest)
            }
        }
    }

    private fun copySingleAsset(assetPath: String, destFile: File) {
        destFile.parentFile?.mkdirs()
        assets.open(assetPath).use { input ->
            FileOutputStream(destFile).use { output ->
                input.copyTo(output, bufferSize = 64 * 1024)
            }
        }
    }
}
