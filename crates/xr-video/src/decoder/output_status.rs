//! Classification of `AMediaCodec_dequeueOutputBuffer` return values.
//!
//! Kept free of NDK types so it compiles and is tested on the host.

/// `AMEDIACODEC_INFO_TRY_AGAIN_LATER`: no output is available yet.
pub(crate) const INFO_TRY_AGAIN_LATER: isize = -1;
/// `AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED`: the output format changed.
pub(crate) const INFO_OUTPUT_FORMAT_CHANGED: isize = -2;
/// `AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED`: deprecated, but codecs can still return it.
pub(crate) const INFO_OUTPUT_BUFFERS_CHANGED: isize = -3;

/// What a `AMediaCodec_dequeueOutputBuffer` return value means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputStatus {
    /// A decoded buffer is ready at this index.
    Buffer(usize),
    /// No frame yet; poll again later. Covers TRY_AGAIN_LATER and OUTPUT_BUFFERS_CHANGED.
    NoFrameYet,
    /// The output format changed; re-read width and height.
    FormatChanged,
    /// Any other negative value is a `media_status_t` error: the codec needs reinitialising.
    Error(isize),
}

/// Classifies the return value of `AMediaCodec_dequeueOutputBuffer`.
pub(crate) fn classify_output_index(index: isize) -> OutputStatus {
    match index {
        i if i >= 0 => OutputStatus::Buffer(i as usize),
        INFO_TRY_AGAIN_LATER | INFO_OUTPUT_BUFFERS_CHANGED => OutputStatus::NoFrameYet,
        INFO_OUTPUT_FORMAT_CHANGED => OutputStatus::FormatChanged,
        err => OutputStatus::Error(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_negative_index_is_a_buffer() {
        assert_eq!(classify_output_index(0), OutputStatus::Buffer(0));
        assert_eq!(classify_output_index(7), OutputStatus::Buffer(7));
    }

    #[test]
    fn info_codes_are_not_errors() {
        assert_eq!(classify_output_index(-1), OutputStatus::NoFrameYet);
        assert_eq!(classify_output_index(-3), OutputStatus::NoFrameYet);
        assert_eq!(classify_output_index(-2), OutputStatus::FormatChanged);
    }

    #[test]
    fn media_status_errors_are_errors() {
        // AMEDIA_ERROR_UNKNOWN, AMEDIA_ERROR_INVALID_OPERATION and AMEDIA_DRM_ERROR_BASE.
        for code in [-10000, -10005, -20000] {
            assert_eq!(classify_output_index(code), OutputStatus::Error(code));
        }
        assert_eq!(classify_output_index(-4), OutputStatus::Error(-4));
    }
}
