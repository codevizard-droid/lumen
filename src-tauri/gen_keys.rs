use minisign_verify::{PublicKey, SecretKey};

fn main() {
    let (pk, sk) = minisign_verify::KeyPair::generate().unwrap();
    
    println!("Public key: {}", pk.to_base64());
    println!("Secret key: {}", sk.to_base64());
    
    // Save to files
    std::fs::write("minisign.pub", pk.to_base64()).unwrap();
    std::fs::write("minisign.sec", sk.to_base64()).unwrap();
    
    println!("\nKeys saved to minisign.pub and minisign.sec");
}
