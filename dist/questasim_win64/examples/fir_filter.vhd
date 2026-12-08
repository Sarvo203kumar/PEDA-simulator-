library ieee;
use ieee.std_logic_1164.all;
use ieee.numeric_std.all;

entity fir_filter is
    port (
        clk      : in  std_logic;
        rst_n    : in  std_logic;
        data_in  : in  signed(7 downto 0);
        data_out : out signed(15 downto 0)
    );
end entity fir_filter;

architecture rtl of fir_filter is
    signal d1, d2 : signed(7 downto 0);
begin
    process(clk, rst_n)
    begin
        if rst_n = '0' then
            d1 <= (others => '0');
            d2 <= (others => '0');
            data_out <= (others => '0');
        elsif rising_edge(clk) then
            d1 <= data_in;
            d2 <= d1;
            data_out <= resize(data_in, 16) + resize(d1, 16) + resize(d2, 16);
        end if;
    end process;
end architecture rtl;
