fn main() {
    lalrpop::process_src().expect("the SDF grammar builds without conflicts");
}
