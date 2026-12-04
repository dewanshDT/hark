/// A rendered image with straight (not premultiplied) alpha.
pub struct Frame {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// `width * height * 4` bytes, top-left first.
    pub rgba: Vec<u8>,
}
