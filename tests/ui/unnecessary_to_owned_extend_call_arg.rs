#![warn(clippy::unnecessary_to_owned)]

struct Buf {
    data: Vec<u8>,
    other: Vec<u8>,
}

impl Buf {
    fn tail(&self) -> &[u8] {
        &self.other
    }

    fn extend_from_other_field(&mut self) {
        self.data.extend(self.other.to_vec());
        //~^ unnecessary_to_owned
    }

    fn extend_from_self(&mut self) {
        // Should not lint: the slice would keep `self` borrowed
        self.data.extend(self.tail().to_vec());
        self.data.extend(self.data[..1].to_vec());
    }
}

fn main() {
    let slice: &[u8] = &[1, 2, 3];
    let mut vec = vec![0u8];

    // Should lint
    vec.extend(slice.to_vec());
    //~^ unnecessary_to_owned
    vec.extend(slice.to_owned());
    //~^ unnecessary_to_owned

    let other_vec = vec![4, 5, 6];
    let vec_ref: &Vec<u8> = &other_vec;
    vec.extend(vec_ref.to_vec());
    //~^ unnecessary_to_owned

    let array_ref = &[4, 5, 6];
    vec.extend(array_ref.to_vec());
    //~^ unnecessary_to_owned

    // Should lint: the slice has to be borrowed
    vec.extend(other_vec.to_vec());
    //~^ unnecessary_to_owned
    let array = [7, 8, 9];
    vec.extend(array.to_vec());
    //~^ unnecessary_to_owned
    let boxed: Box<[u8]> = Box::new([1, 2]);
    vec.extend(boxed.to_vec());
    //~^ unnecessary_to_owned
    vec.extend(slice[1..].to_vec());
    //~^ unnecessary_to_owned

    // Should lint: the `Vec` is behind a reference
    let mut vec2 = vec![0u8];
    let vec_mut = &mut vec2;
    vec_mut.extend(slice.to_vec());
    //~^ unnecessary_to_owned

    // Should not lint
    vec.extend(slice.iter());
    vec.extend(other_vec);

    // Should not lint: self-extend would cause borrow conflict
    vec.extend(vec.to_vec());
    vec.extend(vec[..1].to_vec());
    let mut vecs = [vec![0u8], vec![1u8]];
    vecs[0].extend(vecs[1].to_vec());

    // Should not lint: `extend_from_slice` doesn't accept `&[&u8]`
    let refs: &[&u8] = &[&1, &2];
    vec.extend(refs.to_vec());

    // Should not lint: these don't coerce to `&[u8]`
    let array_ref_ref = &&[1u8, 2, 3];
    vec.extend(array_ref_ref.to_vec());
    let boxed_array: Box<[u8; 3]> = Box::new([1, 2, 3]);
    vec.extend(boxed_array.to_vec());

    // Should not lint: `to_owned` only copies the `&[u8]`
    let slice_ref = &slice;
    vec.extend(slice_ref.to_owned());
}
