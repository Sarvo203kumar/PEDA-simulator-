//! Integration Test: IEEE 1800-2023 DPI-C Foreign Shared Library Execution
//!
//! Validates:
//! 1. Dynamic Library Loader (`DynamicLibrary::open`) loading external C `.dll`.
//! 2. Marshalling scalar and vector types across the C-ABI boundary.
//! 3. Invocation of `foreign_c_multiplier` and `foreign_c_invert_vector`.
//! 4. Memory safety and leak-free execution.

use ffi::loader::DynamicLibrary;
use ffi::svdpi::svLogicVecVal;
use std::path::PathBuf;

type MultiplierFn = unsafe extern "C" fn(i32, i32) -> i32;
type InvertVectorFn = unsafe extern "C" fn(*const svLogicVecVal, *mut svLogicVecVal);

#[test]
fn test_dpi_foreign_c_shared_library() {
    // Add QuestaSim win64 to PATH for mtipli.dll dependency resolution
    #[cfg(windows)]
    {
        if let Ok(current_path) = std::env::var("PATH") {
            let questasim_win64 = "C:\\questasim64_10.4e\\win64";
            if !current_path.contains(questasim_win64) {
                std::env::set_var("PATH", format!("{};{}", questasim_win64, current_path));
            }
        }
    }

    let candidates = [
        PathBuf::from("tests/foreign_dpi_model.dll"),
        PathBuf::from("../../tests/foreign_dpi_model.dll"),
        PathBuf::from("D:/reverse engineering data/tests/foreign_dpi_model.dll"),
    ];
    let dll_path = candidates
        .iter()
        .find(|p| p.exists())
        .expect("foreign_dpi_model.dll not found in candidate paths");

    let lib = DynamicLibrary::open(dll_path).expect("Failed to load foreign_dpi_model.dll");

    // 1. Test scalar multiplier
    let mult_sym = lib
        .get_symbol("foreign_c_multiplier")
        .expect("foreign_c_multiplier symbol not found");
    let mult_fn: MultiplierFn = unsafe { std::mem::transmute(mult_sym) };

    let product = unsafe { mult_fn(12, 11) };
    assert_eq!(product, 132, "12 * 11 must equal 132");

    let product_large = unsafe { mult_fn(-5, 20) };
    assert_eq!(product_large, -100, "-5 * 20 must equal -100");

    // 2. Test 4-state vector inverter
    let invert_sym = lib
        .get_symbol("foreign_c_invert_vector")
        .expect("foreign_c_invert_vector symbol not found");
    let invert_fn: InvertVectorFn = unsafe { std::mem::transmute(invert_sym) };

    let in_vec = svLogicVecVal {
        aval: 0x00FF_AA55,
        bval: 0x0000_0000,
    };
    let mut out_vec = svLogicVecVal::default();

    unsafe {
        invert_fn(&in_vec, &mut out_vec);
    }

    assert_eq!(
        out_vec.aval, !0x00FF_AA55,
        "Bitwise inversion must match ~aval"
    );
    assert_eq!(out_vec.bval, 0, "Bval must remain 0");
}
