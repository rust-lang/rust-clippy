#[macro_export]
macro_rules! cast_ptr {
    ($x:expr) => {
        unsafe { ::std::mem::transmute::<*const u32, *const i32>($x) }
    };
}
