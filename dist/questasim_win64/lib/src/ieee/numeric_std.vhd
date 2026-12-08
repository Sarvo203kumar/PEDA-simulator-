-- ============================================================================
-- IEEE Standard 1076.2: Synthesis Packages - NUMERIC_STD
-- Package: IEEE.NUMERIC_STD
-- ============================================================================

library ieee;
use ieee.std_logic_1164.all;

package numeric_std is
    type unsigned is array (natural range <>) of std_logic;
    type signed   is array (natural range <>) of std_logic;

    -- Arithmetic Operators
    function "+" (l, r : unsigned) return unsigned;
    function "+" (l, r : signed)   return signed;
    function "-" (l, r : unsigned) return unsigned;
    function "-" (l, r : signed)   return signed;
    function "*" (l, r : unsigned) return unsigned;
    function "*" (l, r : signed)   return signed;
    function "/" (l, r : unsigned) return unsigned;
    function "/" (l, r : signed)   return signed;
    function "rem" (l, r : unsigned) return unsigned;
    function "rem" (l, r : signed)   return signed;
    function "mod" (l, r : unsigned) return unsigned;
    function "mod" (l, r : signed)   return signed;

    -- Relational Operators
    function ">"  (l, r : unsigned) return boolean;
    function ">"  (l, r : signed)   return boolean;
    function "<"  (l, r : unsigned) return boolean;
    function "<"  (l, r : signed)   return boolean;
    function "<=" (l, r : unsigned) return boolean;
    function "<=" (l, r : signed)   return boolean;
    function ">=" (l, r : unsigned) return boolean;
    function ">=" (l, r : signed)   return boolean;
    function "="  (l, r : unsigned) return boolean;
    function "="  (l, r : signed)   return boolean;
    function "/=" (l, r : unsigned) return boolean;
    function "/=" (l, r : signed)   return boolean;

    -- Resizing and Conversion Functions
    function resize (arg : unsigned; new_size : natural) return unsigned;
    function resize (arg : signed;   new_size : natural) return signed;
    function to_integer (arg : unsigned) return natural;
    function to_integer (arg : signed)   return integer;
    function to_unsigned (arg, size : natural) return unsigned;
    function to_signed   (arg : integer; size : natural) return signed;
end package numeric_std;
