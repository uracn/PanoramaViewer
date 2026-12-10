import MetalKit
import UIKit

@_silgen_name("pano_load_path") private func panoLoadPath(_ path: UnsafePointer<CChar>) -> Int32
@_silgen_name("pano_drag") private func panoDrag(_ dx: Float, _ dy: Float)
@_silgen_name("pano_zoom") private func panoZoom(_ ratio: Float)
@_silgen_name("pano_reset") private func panoReset()
@_silgen_name("pano_has_image") private func panoHasImage() -> Int32

class ViewController: UIViewController, UIDocumentPickerDelegate {
    private let metalView = MTKView(frame: .zero, device: MTLCreateSystemDefaultDevice())
    private var lastPoint = CGPoint.zero

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = UIColor(red: 0.027, green: 0.043, blue: 0.078, alpha: 1)
        metalView.frame = view.bounds
        metalView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(metalView)

        let pan = UIPanGestureRecognizer(target: self, action: #selector(handlePan(_:)))
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(handlePinch(_:)))
        metalView.addGestureRecognizer(pan)
        metalView.addGestureRecognizer(pinch)

        navigationItem.rightBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .add,
            target: self,
            action: #selector(openImage)
        )
    }

    @objc private func openImage() {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.image], asCopy: true)
        picker.delegate = self
        present(picker, animated: true)
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first else { return }
        if panoLoadPath(url.path) == 0 {
            let alert = UIAlertController(title: "解码失败", message: "无法读取该图片", preferredStyle: .alert)
            alert.addAction(UIAlertAction(title: "确定", style: .default))
            present(alert, animated: true)
        }
    }

    @objc private func handlePan(_ gesture: UIPanGestureRecognizer) {
        let point = gesture.location(in: metalView)
        if gesture.state == .began {
            lastPoint = point
        } else if gesture.state == .changed {
            panoDrag(Float(point.x - lastPoint.x), Float(point.y - lastPoint.y))
            lastPoint = point
        }
    }

    @objc private func handlePinch(_ gesture: UIPinchGestureRecognizer) {
        if gesture.state == .changed {
            panoZoom(1 / Float(gesture.scale))
            gesture.scale = 1
        } else if gesture.state == .ended {
            panoReset()
        }
    }
}
