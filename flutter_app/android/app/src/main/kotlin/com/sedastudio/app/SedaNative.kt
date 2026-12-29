package com.sedastudio.app

object SedaNative {
    init {
        System.loadLibrary("seda_engine")
    }

    external fun startServer(
        port: Int,
        dataDir: String,
        webDir: String,
        modelsDir: String,
        demoWavPath: String,
    ): Int
}
