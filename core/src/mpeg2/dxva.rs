//! The records that a hardware decoder of MPEG-2 takes: laid out as the headers of the video
//! accelerators of Windows (dxva.h) say, so that a host can copy them as they are. Those
//! headers are packed: a slice is 22 bytes, not 24.
#![allow(non_snake_case, dead_code)]
use std::mem::size_of;

/// What a picture is: whole macroblocks, structure, references; 44 bytes
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureParameters {
    pub wDecodedPictureIndex: u16,
    pub wDeblockedPictureIndex: u16,
    /// 0xffff: none
    pub wForwardRefPictureIndex: u16,
    /// 0xffff: none
    pub wBackwardRefPictureIndex: u16,
    pub wPicWidthInMBminus1: u16,
    pub wPicHeightInMBminus1: u16,
    pub bMacroblockWidthMinus1: u8,
    pub bMacroblockHeightMinus1: u8,
    pub bBlockWidthMinus1: u8,
    pub bBlockHeightMinus1: u8,
    pub bBPPminus1: u8,
    /// 1: top field, 2: bottom field, 3: a frame
    pub bPicStructure: u8,
    pub bSecondField: u8,
    /// 1: I
    pub bPicIntra: u8,
    /// 1: B
    pub bPicBackwardPrediction: u8,
    pub bBidirectionalAveragingMode: u8,
    pub bMVprecisionAndChromaRelation: u8,
    /// 1: 4:2:0
    pub bChromaFormat: u8,
    pub bPicScanFixed: u8,
    /// 0: zigzag, 1: alternate
    pub bPicScanMethod: u8,
    pub bPicReadbackRequests: u8,
    pub bRcontrol: u8,
    pub bPicSpatialResid8: u8,
    pub bPicOverflowBlocks: u8,
    pub bPicExtrapolation: u8,
    pub bPicDeblocked: u8,
    pub bPicDeblockConfined: u8,
    pub bPic4MVallowed: u8,
    pub bPicOBMC: u8,
    pub bPicBinPB: u8,
    pub bMV_RPS: u8,
    pub bReservedBits: u8,
    /// f_code of the four (forward horizontal, forward vertical, backward horizontal, backward vertical), 4 bits each
    pub wBitstreamFcodes: u16,
    /// the flags of the picture coding extension, where the driver expects them
    pub wBitstreamPCEelements: u16,
    pub bBitstreamConcealmentNeed: u8,
    pub bBitstreamConcealmentMethod: u8,
}
/// One slice: where it is and how it starts; 22 bytes
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SliceInfo {
    /// macroblock column where the slice starts within its row
    pub wHorizontalPosition: u16,
    pub wVerticalPosition: u16,
    pub dwSliceBitsInBuffer: u32,
    pub dwSliceDataLocation: u32,
    pub bStartCodeBitOffset: u8,
    pub bReservedBits: u8,
    /// where the slice's data begins, in bits from the start of the buffer
    pub wMBbitOffset: u16,
    /// the first macroblock of the slice: a number that only counts from the first one when the whole list is known
    pub wNumberMBsInSlice: u16,
    pub wQuantizerScaleCode: u16,
    pub wBadSliceChopping: u16,
}
/// The quantiser matrices, zigzag order, and which of them are new; 516 bytes
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QmatrixData {
    pub bNewQmatrix: [u8; 4],
    pub Qmatrix: [[u16; 64]; 4],
}
impl Default for QmatrixData {
    fn default() -> QmatrixData { QmatrixData { bNewQmatrix: [0; 4], Qmatrix: [[0; 64]; 4] } }
}
const _: [(); 44] = [(); size_of::<PictureParameters>()];
const _: [(); 22] = [(); size_of::<SliceInfo>()];
const _: [(); 516] = [(); size_of::<QmatrixData>()];
/// The bytes of a value as a C program would see them
pub fn as_bytes<T>(v: &T) -> &[u8] { unsafe { std::slice::from_raw_parts(v as *const T as *const u8, size_of::<T>()) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts() {
        assert_eq!(size_of::<PictureParameters>(), 44);
        assert_eq!(size_of::<SliceInfo>(), 22);
        assert_eq!(size_of::<QmatrixData>(), 516);
        let p = PictureParameters { wDecodedPictureIndex: 0x0102, wBitstreamFcodes: 0x0a0b, ..Default::default() };
        let b = as_bytes(&p);
        assert_eq!(&b[0..2], &[2, 1]);
        assert_eq!(&b[40..42], &[0x0b, 0x0a]);
    }
}
