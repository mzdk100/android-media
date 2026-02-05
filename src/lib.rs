mod constants;
mod mic;
mod player;

use jni::{
    JNIEnv,
    errors::Error,
    objects::{JClass, JObject},
};
pub use {constants::*, mic::*, player::*};

//noinspection SpellCheckingInspection
fn load_class<'a>(
    env: &JNIEnv<'a>,
    context: &JObject<'a>,
    class_name: &'a str,
) -> Result<JClass<'a>, Error> {
    let mut env = unsafe { env.unsafe_clone() };
    // 使用上下文对象获取 ClassLoader，并使用它来查找 Mic 类
    let class_loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;

    // 使用 ClassLoader 加载
    let class = env
        .call_method(
            class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[(&env.new_string(class_name)?).into()],
        )?
        .l()?;

    Ok(class.into())
}
