//! `Uploader::decompressBounded()`: PHP's incremental gzip decoder with a
//! limit for the output.
//!
//! As PHP's `inflate_add()`: a member that ends inside a block ends the
//! block, the next block starts a new member, and data that stops too early
//! is no error.
//!
//! Upstream: none

use std::result::Result as StdResult;

use flate2::{Decompress, FlushDecompress, Status};

use crate::exception::{Error, Result};

/// The window of `inflate_init(ZLIB_ENCODING_GZIP)`.
const WINDOW_BITS: u8 = 15;

/// The error for a chunk with more bytes than `chunk_size`.
pub(super) fn too_large(chunk_index: i64, length: i64, chunk_size: i64) -> Error {
    Error::Validation(format!(
        "Decompressed chunk {chunk_index} size of {length} bytes exceeds maximum allowed chunk size of {chunk_size} bytes."
    ))
}

/// `decompressBounded($compressed, $chunkIndex)`.
pub(super) fn decompress(compressed: &[u8], chunk_index: i64, chunk_size: i64) -> Result<Vec<u8>> {
    // DEFLATE makes at most about 1032 bytes of one, so the block size keeps
    // the peak near the limit.
    let block_size = usize::try_from((chunk_size / 1032).clamp(4096, 64 * 1024)).unwrap_or(4096);
    let mut decoder = Decompress::new_gzip(WINDOW_BITS);
    let mut has_ended = false;
    let mut output = Vec::new();
    for block in compressed.chunks(block_size) {
        if has_ended {
            decoder = Decompress::new_gzip(WINDOW_BITS);
        }
        has_ended = inflate(&mut decoder, block, &mut output).map_err(|_| {
            Error::Validation(format!(
                "Failed to decompress gzip chunk {chunk_index}. The data appears to be corrupted."
            ))
        })?;
        let length = i64::try_from(output.len()).unwrap_or(i64::MAX);
        if length > chunk_size {
            return Err(too_large(chunk_index, length, chunk_size));
        }
    }
    Ok(output)
}

/// Adds the bytes of `block` to `output`; whether the member ended.
fn inflate(
    decoder: &mut Decompress,
    mut block: &[u8],
    output: &mut Vec<u8>,
) -> StdResult<bool, flate2::DecompressError> {
    loop {
        output.reserve(32 * 1024);
        let (read, written) = (decoder.total_in(), decoder.total_out());
        let status = decoder.decompress_vec(block, output, FlushDecompress::Sync)?;
        if status == Status::StreamEnd {
            return Ok(true);
        }
        let consumed = usize::try_from(decoder.total_in() - read).unwrap_or(usize::MAX);
        block = block.get(consumed..).unwrap_or_default();
        let is_idle = consumed == 0 && decoder.total_out() == written;
        if is_idle || (block.is_empty() && output.len() < output.capacity()) {
            return Ok(false);
        }
    }
}
