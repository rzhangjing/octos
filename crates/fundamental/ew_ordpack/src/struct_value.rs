//! `#[ordpack(struct)]` 的固定宽度字段协议。
//!
//! 这个 trait 只由定宽基础类型和定长数组实现；派生出来的 `struct` 容器本身
//! 不实现它，因此 `struct` 模式不能嵌套另一个 `struct` 模式类型。

use crate::{Decoder, Encoder, Error, ErrorKind, Reader, Writer};

/// 固定宽度结构体中的一个字段。
///
/// 字段的线格式是**固定宽度、小端、无任何头部**。`SIZE` 在编译期已知，因此
/// 整个结构体的负载长度也是编译期常量。
pub trait StructValue: Sized {
    /// 该字段在负载中占用的固定字节数。
    const SIZE: usize;
    /// 用于 schema 指纹的浅层形状标签。
    const KIND: u64;

    /// 按固定宽度小端写入该字段。
    fn encode_struct<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error>;

    /// 按固定宽度小端读取该字段。
    fn decode_struct<'de, R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error>;
}

/// 为标准定宽数字实现固定宽度小端编解码。
macro_rules! impl_struct_number {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl StructValue for $ty {
                const SIZE: usize = ::core::mem::size_of::<$ty>();
                const KIND: u64 =
                    crate::fingerprint_init(concat!("struct:", stringify!($ty)));

                #[inline]
                fn encode_struct<W: Writer>(
                    &self,
                    encoder: &mut Encoder<W>,
                ) -> Result<(), Error> {
                    encoder.write_raw(&self.to_le_bytes())
                }

                #[inline]
                fn decode_struct<'de, R: Reader<'de>>(
                    decoder: &mut Decoder<'de, R>,
                ) -> Result<Self, Error> {
                    let bytes = decoder.read_raw(Self::SIZE)?;
                    let mut out = [0u8; ::core::mem::size_of::<$ty>()];
                    out.copy_from_slice(bytes);
                    Ok(<$ty>::from_le_bytes(out))
                }
            }
        )+
    };
}

impl_struct_number!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);

impl StructValue for bool {
    const SIZE: usize = 1;
    const KIND: u64 = crate::fingerprint_init("struct:bool");

    #[inline]
    fn encode_struct<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_u8(u8::from(*self))
    }

    #[inline]
    fn decode_struct<'de, R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(decoder.err(ErrorKind::InvalidBool(value))),
        }
    }
}

impl StructValue for char {
    const SIZE: usize = 4;
    const KIND: u64 = crate::fingerprint_init("struct:char");

    #[inline]
    fn encode_struct<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_u32_le(*self as u32)
    }

    #[inline]
    fn decode_struct<'de, R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let value = decoder.read_u32_le()?;
        char::from_u32(value).ok_or_else(|| decoder.err(ErrorKind::InvalidChar(value)))
    }
}

impl<T: StructValue, const N: usize> StructValue for [T; N] {
    const SIZE: usize = T::SIZE * N;
    const KIND: u64 = crate::fingerprint_combine(
        crate::fingerprint_init("struct:array"),
        &[T::KIND, N as u64],
    );

    fn encode_struct<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        for item in self {
            item.encode_struct(encoder)?;
        }
        Ok(())
    }

    fn decode_struct<'de, R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        // 用 `Option<T>` 槽位避免对元素类型施加 `Default` 约束，并保证任意
        // 长度的数组都能在没有 alloc 的 core-only 环境中安全解码。
        let mut slots: [Option<T>; N] = ::core::array::from_fn(|_| None);
        for slot in &mut slots {
            *slot = Some(T::decode_struct(decoder)?);
        }
        Ok(slots.map(|slot| slot.expect("every array slot was initialized before mapping")))
    }
}
