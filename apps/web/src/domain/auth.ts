import { z } from "zod";

export const DEFAULT_TIMEZONE = "Asia/Ho_Chi_Minh";

export const emailSchema = z
  .string()
  .trim()
  .min(1, "Email không được để trống")
  .max(255, "Email không được vượt quá 255 ký tự")
  .email("Định dạng email không hợp lệ")
  .transform((val) => val.toLowerCase());

export const passwordSchema = z
  .string()
  .min(8, "Mật khẩu phải có ít nhất 8 ký tự")
  .max(128, "Mật khẩu không được vượt quá 128 ký tự");

export const displayNameSchema = z
  .string()
  .trim()
  .max(100, "Tên hiển thị không được vượt quá 100 ký tự")
  .optional()
  .default("");

export const registerSchema = z.object({
  email: emailSchema,
  password: passwordSchema,
  display_name: displayNameSchema,
  timezone: z.string().trim().min(1).optional().default(DEFAULT_TIMEZONE),
});

export const loginSchema = z.object({
  email: emailSchema,
  password: z.string().min(1, "Mật khẩu không được để trống"),
});

export const forgotPasswordSchema = z.object({
  email: emailSchema,
});

export const resetPasswordSchema = z
  .object({
    token: z
      .string()
      .trim()
      .min(16, "Mã đặt lại mật khẩu không hợp lệ hoặc đã hết hạn"),
    new_password: passwordSchema,
    confirm_password: z.string().min(1, "Vui lòng nhập lại mật khẩu mới"),
  })
  .refine((data) => data.new_password === data.confirm_password, {
    path: ["confirm_password"],
    message: "Mật khẩu xác nhận không khớp",
  });

export const changePasswordSchema = z
  .object({
    current_password: z.string().min(1, "Vui lòng nhập mật khẩu hiện tại"),
    new_password: passwordSchema,
    confirm_password: z.string().min(1, "Vui lòng xác nhận mật khẩu mới"),
  })
  .refine((data) => data.new_password === data.confirm_password, {
    path: ["confirm_password"],
    message: "Mật khẩu xác nhận không khớp",
  });

export type RegisterFormValues = z.input<typeof registerSchema>;
export type LoginFormValues = z.input<typeof loginSchema>;
export type ForgotPasswordFormValues = z.input<typeof forgotPasswordSchema>;
export type ResetPasswordFormValues = z.input<typeof resetPasswordSchema>;
export type ChangePasswordFormValues = z.input<typeof changePasswordSchema>;
