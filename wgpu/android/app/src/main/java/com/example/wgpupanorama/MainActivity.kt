package com.example.wgpupanorama

import android.app.Activity
import android.net.Uri
import android.os.Bundle
import android.view.Choreographer
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import java.io.File

class MainActivity : Activity() {
    companion object {
        init {
            System.loadLibrary("wgpu_panorama")
        }
    }

    private external fun nativeLoadPath(path: String): Boolean
    private external fun nativeDrag(dx: Float, dy: Float)
    private external fun nativeZoom(ratio: Float)
    private external fun nativeReset()
    private external fun nativeHasImage(): Boolean
    private external fun nativeSurfaceCreated(surface: android.view.Surface): Boolean
    private external fun nativeSurfaceChanged(surface: android.view.Surface, width: Int, height: Int)
    private external fun nativeSurfaceDestroyed()
    private external fun nativeRenderFrame()

    private lateinit var scaleDetector: ScaleGestureDetector
    private lateinit var choreographer: Choreographer
    private var framesRunning = false
    private var lastX = 0f
    private var lastY = 0f

    private val frameCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            if (!framesRunning) return
            nativeRenderFrame()
            choreographer.postFrameCallback(this)
        }
    }

    private val openDocument = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let { loadUri(it) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        choreographer = Choreographer.getInstance()

        val container = FrameLayout(this)
        val surfaceView = SurfaceView(this)
        surfaceView.setBackgroundColor(0xFF070B14.toInt())
        surfaceView.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                if (!nativeSurfaceCreated(holder.surface)) {
                    Toast.makeText(this@MainActivity, "无法创建 GPU surface", Toast.LENGTH_SHORT).show()
                }
                startFrames()
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                nativeSurfaceChanged(holder.surface, width, height)
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                stopFrames()
                nativeSurfaceDestroyed()
            }
        })
        surfaceView.setOnTouchListener { _, event -> onTouch(event) }
        container.addView(surfaceView)
        setContentView(container)

        scaleDetector = ScaleGestureDetector(this, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScale(detector: ScaleGestureDetector): Boolean {
                nativeZoom(1f / detector.scaleFactor)
                return true
            }
        })

        openImage()
    }

    private fun startFrames() {
        if (framesRunning) return
        framesRunning = true
        choreographer.postFrameCallback(frameCallback)
    }

    private fun stopFrames() {
        framesRunning = false
        choreographer.removeFrameCallback(frameCallback)
    }

    private fun openImage() {
        openDocument.launch(arrayOf("image/*"))
    }

    private fun loadUri(uri: Uri) {
        val temp = File(cacheDir, "panorama.img")
        contentResolver.openInputStream(uri)?.use { input ->
            temp.outputStream().use { output -> input.copyTo(output) }
        }
        if (!nativeLoadPath(temp.absolutePath)) {
            Toast.makeText(this, "图片解码失败", Toast.LENGTH_SHORT).show()
        }
    }

    private fun onTouch(event: MotionEvent): Boolean {
        scaleDetector.onTouchEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                lastX = event.x
                lastY = event.y
            }
            MotionEvent.ACTION_MOVE -> {
                if (scaleDetector.isInProgress) return true
                nativeDrag(event.x - lastX, event.y - lastY)
                lastX = event.x
                lastY = event.y
            }
            MotionEvent.ACTION_UP -> {
                if (event.eventTime - event.downTime < 200) openImage()
            }
        }
        return true
    }
}
