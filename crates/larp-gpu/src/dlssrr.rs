//! NVIDIA DLSS Ray Reconstruction (NGX feature 13) in place of DLSS Super
//! Resolution where the layer answers the title's FidelityFX upscaler
//! ([`crate::dlss`]).
//!
//! Nothing here runs unless NGX was made ready ([`crate::dlss::prepare`],
//! NVIDIA's cards only) and it said Ray Reconstruction is there
//! ([`available`]); every failure leaves DLSS Super Resolution running as
//! before, with one line saying why.

use std::sync::OnceLock;

/// Whether NGX offers Ray Reconstruction, set once by [`crate::dlss::prepare`].
static AVAILABLE: OnceLock<Result<(), String>> = OnceLock::new();

/// Ray Reconstruction's state on this machine, from NGX's capability map
/// (`SuperSamplingDenoising.*`, `nvsdk_ngx_defs_dlssd.h`): its model
/// library found and loaded (`Available`), the driver new enough
/// (`NeedsUpdatedDriver`, with the least version it needs), and the
/// feature's initialisation not refused (`FeatureInitResult`). A key NGX
/// does not give refuses nothing but `Available`.
pub(crate) fn availability_of(
    available: Option<i32>,
    needs_driver: Option<i32>,
    init_result: Option<i32>,
    min_driver: (Option<u32>, Option<u32>),
) -> Result<(), String> {
    if needs_driver.is_some_and(|v| v != 0) {
        return Err(match min_driver {
            (Some(major), Some(minor)) => format!("Ray Reconstruction needs driver {major}.{minor} or newer"),
            (Some(major), None) => format!("Ray Reconstruction needs driver {major} or newer"),
            _ => "Ray Reconstruction needs a newer driver".to_owned(),
        });
    }
    if available != Some(1) {
        return Err(format!(
            "Ray Reconstruction is not available (SuperSamplingDenoising.Available {available:?}): nvngx_dlssd.dll \
             not found or not loaded; model folder {}",
            crate::dlss::model_folder().as_deref().unwrap_or("none (the program's own)")
        ));
    }
    if let Some(result) = init_result
        && !crate::dlss::succeeded(result as u32)
    {
        return Err(format!(
            "Ray Reconstruction is denied for this application or could not be initialised \
             (SuperSamplingDenoising.FeatureInitResult {})",
            crate::dlss::result_text(result as u32)
        ));
    }
    Ok(())
}

/// Called once, by [`crate::dlss::prepare`], with what NGX said.
pub(crate) fn set_available(availability: Result<(), String>) {
    let _ = AVAILABLE.set(availability);
}

/// Whether Ray Reconstruction can run on this machine: Err says why not
/// (also where NGX was never made ready: other vendors, or DLSS refused).
#[allow(dead_code)] // (read once the feature is evaluated)
pub(crate) fn available() -> Result<(), &'static str> {
    match AVAILABLE.get() {
        Some(Ok(())) => Ok(()),
        Some(Err(why)) => Err(why.as_str()),
        None => Err("NGX is not ready (DLSS's line says why)"),
    }
}

#[cfg(test)]
mod tests {
    use super::availability_of;

    const NGX_SUCCESS: i32 = 1;

    #[test]
    fn a_ready_feature_is_available() {
        assert_eq!(availability_of(Some(1), Some(0), Some(NGX_SUCCESS), (None, None)), Ok(()));
        // A driver that gives no init result or no driver flag is not refused for it.
        assert_eq!(availability_of(Some(1), None, None, (None, None)), Ok(()));
    }

    #[test]
    fn a_missing_model_names_its_library_and_folder() {
        for available in [None, Some(0)] {
            let why = availability_of(available, Some(0), Some(NGX_SUCCESS), (None, None)).unwrap_err();
            assert!(why.contains("nvngx_dlssd.dll"), "{why}");
            assert!(why.contains("model folder"), "{why}");
        }
    }

    #[test]
    fn an_old_driver_names_the_minimum_it_needs() {
        let why = availability_of(Some(1), Some(1), Some(NGX_SUCCESS), (Some(580), Some(0))).unwrap_err();
        assert!(why.contains("580.0"), "{why}");
        // Without the version NGX still says the driver is too old.
        let why = availability_of(Some(1), Some(1), Some(NGX_SUCCESS), (None, None)).unwrap_err();
        assert!(why.contains("driver"), "{why}");
    }

    #[test]
    fn a_failed_feature_init_is_shown_as_ngx_names_it() {
        let why = availability_of(Some(1), Some(0), Some(0xBAD0_0011_u32 as i32), (None, None)).unwrap_err();
        assert!(why.contains("0xbad00011"), "{why}");
        assert!(why.contains("Denied"), "{why}");
    }
}
