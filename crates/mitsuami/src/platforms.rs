//! `platform!`: compile-time choice between per-platform code.

/// Picks an expression by target platform, at compile time: code for other
/// platforms is never compiled. Arms are `macos`, `windows`, `linux`, several
/// of them joined with `|`, and a final `_` for everything else. The first
/// matching arm wins. Arms may have different types, since only one exists.
///
/// On Linux, `gtk` and `kde` name the toolkit: `kde` matches when mitsuami
/// is built with its `kde` feature (Qt Quick and Kirigami), `gtk` when it
/// isn't. `linux` matches either, so put `kde` or `gtk` arms before it.
/// On Windows, `win32` matches when mitsuami is built with its `win32`
/// feature (the classic controls), `winui` when it isn't; `windows`
/// matches either. Code that names `mitsuami::winui` goes in a `winui` arm.
///
/// With the `win32-fallback` feature both Windows toolkits are built and
/// the app runs on one, chosen as it starts ([`toolkit`](crate::toolkit)):
/// `winui` and `win32` arms are then picked at run time, so they're all
/// compiled, with the `windows` and `_` arms after them, and share a
/// type. Windows is covered by a `windows` or `_` arm, or by both a
/// `winui` and a `win32` arm. The `gtk-kde` feature does the same on
/// Linux, with `gtk` and `kde` arms, and `linux` or both of them to
/// cover it.
///
/// ```ignore
/// fn preferences() -> impl View {
///     let model = use_preferences();
///     platform! {
///         macos => mac::preferences_window(model),
///         windows | linux => preferences_page(model),
///     }
/// }
/// ```
///
/// Without a `_` arm, building for a platform no arm names is an error, so a
/// missing screen can't ship by accident.
#[macro_export]
macro_rules! platform {
    ($($arms:tt)+) => {
        $crate::__platform!(@arms __platform_value '__platform [] [] [] $($arms)+)
    };
}

// The arms become a labeled block that breaks with the first that matches:
// an arm for this platform breaks, those for others aren't compiled, and
// an arm picked at run time breaks if the toolkit is its own. Arms that
// break can each move the same values. The state carried along: the
// platforms earlier arms took (`seen`, for `cfg`), the toolkits earlier
// arms take at run time (`rseen`), and the statements so far (`out`); per
// arm, its platforms (`p`) and run-time toolkits (`r`).

#[doc(hidden)]
#[macro_export]
macro_rules! __platform {
    // `_` arm: everything no earlier arm matched.
    (@arms $v:ident $l:lifetime [$($seen:tt)*] $rseen:tt [$($out:tt)*] _ => $e:expr $(,)?) => {{
        #[allow(unreachable_code, clippy::unused_unit)]
        let $v = $l: {
            $($out)*
            #[cfg(not(any($($seen)*)))]
            {
                break $l $e;
            }
            $crate::__platform_unmatched()
        };
        $v
    }};
    // No arms left and no `_`.
    (@arms $v:ident $l:lifetime [$($seen:tt)*] [$($rseen:tt)*] [$($out:tt)*]) => {{
        #[allow(unreachable_code, clippy::unused_unit)]
        let $v = $l: {
            $($out)*
            #[cfg(all(not(any($($seen)*)), not(target_os = "windows"), not(target_os = "linux")))]
            ::core::compile_error!("platform!: no arm for this platform; add one, or a `_` arm");
            $crate::__platform_cover!([$($seen)*] $($rseen)*);
            $crate::__platform_unmatched()
        };
        $v
    }};
    // Start of an arm: collect its platforms.
    (@arms $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $($rest:tt)+) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [] [] $($rest)+)
    };

    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt macos $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "macos",] $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt windows $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "windows",] $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt linux $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "linux",] $r $($rest)*)
    };
    // The toolkits: what they mean was settled when mitsuami was built.
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt gtk $($rest:tt)*) => {
        $crate::__platform_gtk!($v $l $seen $rseen $out $p $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt kde $($rest:tt)*) => {
        $crate::__platform_kde!($v $l $seen $rseen $out $p $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt winui $($rest:tt)*) => {
        $crate::__platform_winui!($v $l $seen $rseen $out $p $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt win32 $($rest:tt)*) => {
        $crate::__platform_win32!($v $l $seen $rseen $out $p $r $($rest)*)
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt | $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out $p $r $($rest)*)
    };
    // An arm that names nothing.
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [] [] => $($rest:tt)*) => {
        ::core::compile_error!("platform!: an arm names no platform; use macos, windows, linux, gtk, kde, winui, win32 or `_`")
    };
    // End of an arm: emit it, guarded against earlier arms.
    (
        @names $v:ident $l:lifetime [$($seen:tt)*] [$($rseen:tt)*] [$($out:tt)*] [$($p:tt)*] [$($r:tt)*]
        => $e:expr $(, $($rest:tt)*)?
    ) => {
        $crate::__platform!(
            @arms $v $l [$($seen)* $($p)*] [$($rseen)* $($r)*]
            [
                $($out)*
                #[cfg(all(any($($p)*), not(any($($seen)*))))]
                {
                    break $l $e;
                }
                $crate::__platform_when!($l [$($seen)*] [$($r)*] $e);
            ]
            $($($rest)*)?
        )
    };
    (@names $v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt $r:tt $other:tt $($rest:tt)*) => {
        ::core::compile_error!(::core::concat!(
            "platform!: unknown platform `",
            ::core::stringify!($other),
            "`; use macos, windows, linux, gtk, kde, winui, win32, `|` between them, or `_`"
        ))
    };
}

/// An arm's run-time toolkits: it breaks when the app runs on one of them,
/// in a block for each OS so another OS's toolkits aren't compiled.
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_when {
    ($l:lifetime $seen:tt [] $e:expr) => {};
    ($l:lifetime $seen:tt [$($r:ident)+] $e:expr) => {
        $crate::__platform_when!(@split $l $seen [] [] $e; $($r)+)
    };
    (@split $l:lifetime $seen:tt [$($w:ident)*] $x:tt $e:expr; winui $($rest:ident)*) => {
        $crate::__platform_when!(@split $l $seen [$($w)* winui] $x $e; $($rest)*)
    };
    (@split $l:lifetime $seen:tt [$($w:ident)*] $x:tt $e:expr; win32 $($rest:ident)*) => {
        $crate::__platform_when!(@split $l $seen [$($w)* win32] $x $e; $($rest)*)
    };
    (@split $l:lifetime $seen:tt $w:tt [$($x:ident)*] $e:expr; gtk $($rest:ident)*) => {
        $crate::__platform_when!(@split $l $seen $w [$($x)* gtk] $e; $($rest)*)
    };
    (@split $l:lifetime $seen:tt $w:tt [$($x:ident)*] $e:expr; kde $($rest:ident)*) => {
        $crate::__platform_when!(@split $l $seen $w [$($x)* kde] $e; $($rest)*)
    };
    (@split $l:lifetime $seen:tt $w:tt $x:tt $e:expr;) => {
        $crate::__platform_when!(@os "windows" $l $seen $w $e);
        $crate::__platform_when!(@os "linux" $l $seen $x $e);
    };
    (@os $os:literal $l:lifetime $seen:tt [] $e:expr) => {};
    (@os $os:literal $l:lifetime [$($seen:tt)*] [$($r:ident)+] $e:expr) => {
        #[cfg(all(target_os = $os, not(any($($seen)*))))]
        {
            if ::core::matches!($crate::toolkit(), $($crate::__platform_toolkit!($r))|+) {
                break $l $e;
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __platform_toolkit {
    (winui) => {
        $crate::Toolkit::WinUI
    };
    (win32) => {
        $crate::Toolkit::Win32
    };
    (gtk) => {
        $crate::Toolkit::Gtk
    };
    (kde) => {
        $crate::Toolkit::Kirigami
    };
}

/// Without a `_` arm, Windows and Linux are each covered by an arm for the
/// OS, or by arms for both of its toolkits when they're picked at run time.
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_cover {
    ([$($seen:tt)*] $($r:ident)*) => {
        $crate::__platform_cover!(@scan [$($seen)*] [] [] [] [] $($r)*)
    };
    (@scan $seen:tt $a:tt $b:tt $c:tt $d:tt winui $($rest:ident)*) => {
        $crate::__platform_cover!(@scan $seen [yes] $b $c $d $($rest)*)
    };
    (@scan $seen:tt $a:tt $b:tt $c:tt $d:tt win32 $($rest:ident)*) => {
        $crate::__platform_cover!(@scan $seen $a [yes] $c $d $($rest)*)
    };
    (@scan $seen:tt $a:tt $b:tt $c:tt $d:tt gtk $($rest:ident)*) => {
        $crate::__platform_cover!(@scan $seen $a $b [yes] $d $($rest)*)
    };
    (@scan $seen:tt $a:tt $b:tt $c:tt $d:tt kde $($rest:ident)*) => {
        $crate::__platform_cover!(@scan $seen $a $b $c [yes] $($rest)*)
    };
    (@scan $seen:tt $a:tt $b:tt $c:tt $d:tt) => {
        $crate::__platform_cover!(@os "windows" $seen $a $b);
        $crate::__platform_cover!(@os "linux" $seen $c $d);
    };
    (@os $os:literal $seen:tt [yes] [yes]) => {};
    (@os $os:literal [$($seen:tt)*] $a:tt $b:tt) => {
        #[cfg(all(target_os = $os, not(any($($seen)*))))]
        ::core::compile_error!("platform!: no arm for this platform; add one, or a `_` arm");
    };
}

/// Where an arm picked at run time leaves nothing, which `platform!`'s
/// checks rule out.
#[doc(hidden)]
pub fn __platform_unmatched() -> ! {
    unreachable!("platform!: no arm for this toolkit")
}

// `kde` is Linux with the `kde` feature; `gtk` is Linux without it. With
// `gtk-kde` (and not `kde`) both are run-time toolkits. A toolkit that
// isn't built in adds `any()`, which never matches.

#[cfg(feature = "kde")]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_kde {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "linux",] $r $($rest)*)
    };
}

#[cfg(feature = "kde")]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_gtk {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* any(),] $r $($rest)*)
    };
}

#[cfg(all(feature = "gtk-kde", not(feature = "kde")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_kde {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt [$($r:tt)*] $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out $p [$($r)* kde] $($rest)*)
    };
}

#[cfg(all(feature = "gtk-kde", not(feature = "kde")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_gtk {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt [$($r:tt)*] $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out $p [$($r)* gtk] $($rest)*)
    };
}

#[cfg(not(any(feature = "kde", feature = "gtk-kde")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_kde {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* any(),] $r $($rest)*)
    };
}

#[cfg(all(feature = "gtk", not(any(feature = "kde", feature = "gtk-kde"))))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_gtk {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "linux",] $r $($rest)*)
    };
}

#[cfg(not(any(feature = "gtk", feature = "kde", feature = "gtk-kde")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_gtk {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* any(),] $r $($rest)*)
    };
}

// `win32` is Windows with the `win32` feature; `winui` is Windows without
// it. With `win32-fallback` (and not `win32`) both are run-time toolkits.

#[cfg(feature = "win32")]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_win32 {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "windows",] $r $($rest)*)
    };
}

#[cfg(feature = "win32")]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_winui {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* any(),] $r $($rest)*)
    };
}

#[cfg(all(feature = "win32-fallback", not(feature = "win32")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_win32 {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt [$($r:tt)*] $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out $p [$($r)* win32] $($rest)*)
    };
}

#[cfg(all(feature = "win32-fallback", not(feature = "win32")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_winui {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt $p:tt [$($r:tt)*] $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out $p [$($r)* winui] $($rest)*)
    };
}

#[cfg(not(any(feature = "win32", feature = "win32-fallback")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_win32 {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* any(),] $r $($rest)*)
    };
}

#[cfg(not(any(feature = "win32", feature = "win32-fallback")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __platform_winui {
    ($v:ident $l:lifetime $seen:tt $rseen:tt $out:tt [$($p:tt)*] $r:tt $($rest:tt)*) => {
        $crate::__platform!(@names $v $l $seen $rseen $out [$($p)* target_os = "windows",] $r $($rest)*)
    };
}
