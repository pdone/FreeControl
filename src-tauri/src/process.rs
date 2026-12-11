//! 子进程启动的共享口径：Windows 上隐藏控制台窗口，其它平台是空操作。

use std::process::Command;

/// 给命令追加「不弹控制台窗口」标志。
pub fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
