(module
  (import "env" "sin" (func $sin (param f32) (result f32)))
  (import "env" "cos" (func $cos (param f32) (result f32)))
  (import "env" "tan" (func $tan (param f32) (result f32)))
  (import "env" "atan2" (func $atan2 (param f32 f32) (result f32)))
  (import "env" "asin" (func $asin (param f32) (result f32)))
  (import "env" "present" (func $present (param i32 i32 i32)))
  (memory (export "memory") 1 4096)

  (func $render (export "render")
    (param $src i32) (param $dst i32)
    (param $sw i32) (param $sh i32)
    (param $ow i32) (param $oh i32)
    (param $yaw f32) (param $pitch f32) (param $fov f32)
    (local $x i32) (local $y i32)
    (local $aspect f32) (local $tanhalf f32)
    (local $cp f32) (local $sp f32) (local $cy f32) (local $sy f32)
    (local $fx f32) (local $fy f32) (local $inv f32)
    (local $nx f32) (local $ny f32) (local $nz f32)
    (local $y1 f32) (local $z1 f32) (local $x2 f32) (local $z2 f32)
    (local $lon f32) (local $lat f32) (local $u f32) (local $v f32)
    (local $sxi i32) (local $syi i32) (local $si i32) (local $di i32)

    (local.set $aspect (f32.div (f32.convert_i32_u (local.get $ow)) (f32.convert_i32_u (local.get $oh))))
    (local.set $tanhalf (call $tan (f32.div (local.get $fov) (f32.const 2))))
    (local.set $cp (call $cos (local.get $pitch)))
    (local.set $sp (call $sin (local.get $pitch)))
    (local.set $cy (call $cos (local.get $yaw)))
    (local.set $sy (call $sin (local.get $yaw)))

    (block $done
      (loop $rows
        (br_if $done (i32.ge_u (local.get $y) (local.get $oh)))
        (local.set $x (i32.const 0))
        (block $rowdone
          (loop $cols
            (br_if $rowdone (i32.ge_u (local.get $x) (local.get $ow)))

            (local.set $fx
              (f32.mul
                (f32.mul
                  (f32.sub
                    (f32.mul
                      (f32.div
                        (f32.add (f32.convert_i32_u (local.get $x)) (f32.const 0.5))
                        (f32.convert_i32_u (local.get $ow)))
                      (f32.const 2))
                    (f32.const 1))
                  (local.get $aspect))
                (local.get $tanhalf)))
            (local.set $fy
              (f32.mul
                (f32.sub
                  (f32.const 1)
                  (f32.mul
                    (f32.mul
                      (f32.div
                        (f32.add (f32.convert_i32_u (local.get $y)) (f32.const 0.5))
                        (f32.convert_i32_u (local.get $oh)))
                      (f32.const 2))
                    (f32.const 1)))
                (local.get $tanhalf)))
            (local.set $inv
              (f32.div
                (f32.const 1)
                (f32.sqrt
                  (f32.add
                    (f32.const 1)
                    (f32.add
                      (f32.mul (local.get $fx) (local.get $fx))
                      (f32.mul (local.get $fy) (local.get $fy)))))))
            (local.set $nx (f32.mul (local.get $fx) (local.get $inv)))
            (local.set $ny (f32.mul (local.get $fy) (local.get $inv)))
            (local.set $nz (f32.neg (local.get $inv)))

            (local.set $y1
              (f32.sub
                (f32.mul (local.get $ny) (local.get $cp))
                (f32.mul (local.get $nz) (local.get $sp))))
            (local.set $z1
              (f32.add
                (f32.mul (local.get $ny) (local.get $sp))
                (f32.mul (local.get $nz) (local.get $cp))))
            (local.set $x2
              (f32.add
                (f32.mul (local.get $nx) (local.get $cy))
                (f32.mul (local.get $z1) (local.get $sy))))
            (local.set $z2
              (f32.add
                (f32.mul (f32.neg (local.get $nx)) (local.get $sy))
                (f32.mul (local.get $z1) (local.get $cy))))

            (local.set $lon (call $atan2 (local.get $x2) (f32.neg (local.get $z2))))
            (local.set $lat
              (call $asin
                (f32.min
                  (f32.max (local.get $y1) (f32.const -1))
                  (f32.const 1))))
            (local.set $u
              (f32.add
                (f32.div (local.get $lon) (f32.const 6.2831855))
                (f32.const 0.5)))
            (local.set $u (f32.sub (local.get $u) (f32.floor (local.get $u))))
            (local.set $v
              (f32.sub
                (f32.const 0.5)
                (f32.div (local.get $lat) (f32.const 3.1415927))))
            (local.set $v
              (f32.min (f32.max (local.get $v) (f32.const 0)) (f32.const 0.999999)))

            (local.set $sxi
              (select
                (i32.trunc_f32_u (f32.mul (local.get $u) (f32.convert_i32_u (local.get $sw))))
                (i32.sub (local.get $sw) (i32.const 1))
                (i32.lt_u
                  (i32.trunc_f32_u (f32.mul (local.get $u) (f32.convert_i32_u (local.get $sw))))
                  (i32.sub (local.get $sw) (i32.const 1)))))
            (local.set $syi
              (select
                (i32.trunc_f32_u (f32.mul (local.get $v) (f32.convert_i32_u (local.get $sh))))
                (i32.sub (local.get $sh) (i32.const 1))
                (i32.lt_u
                  (i32.trunc_f32_u (f32.mul (local.get $v) (f32.convert_i32_u (local.get $sh))))
                  (i32.sub (local.get $sh) (i32.const 1)))))

            (local.set $si
              (i32.add
                (local.get $src)
                (i32.shl
                  (i32.add (i32.mul (local.get $syi) (local.get $sw)) (local.get $sxi))
                  (i32.const 2))))
            (local.set $di
              (i32.add
                (local.get $dst)
                (i32.shl
                  (i32.add (i32.mul (local.get $y) (local.get $ow)) (local.get $x))
                  (i32.const 2))))

            (i32.store8 (local.get $di) (i32.load8_u (local.get $si)))
            (i32.store8 (i32.add (local.get $di) (i32.const 1)) (i32.load8_u (i32.add (local.get $si) (i32.const 1))))
            (i32.store8 (i32.add (local.get $di) (i32.const 2)) (i32.load8_u (i32.add (local.get $si) (i32.const 2))))
            (i32.store8 (i32.add (local.get $di) (i32.const 3)) (i32.const 255))

            (local.set $x (i32.add (local.get $x) (i32.const 1)))
            (br $cols)
          )
        )
        (local.set $y (i32.add (local.get $y) (i32.const 1)))
        (br $rows)
      )
    )

    (call $present (local.get $dst) (local.get $ow) (local.get $oh))
  )
)
